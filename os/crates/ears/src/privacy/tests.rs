use super::*;
use pai_bus::{Header, Kind};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const CLOCK: &str = "kernel-boot";
const GATE: &str = "0123456789abcdef";
const ANOTHER_GATE: &str = "fedcba9876543210";
const START: u64 = 10_000_000;

/// The gate's word number `seq`, said at `at_us`.
fn word(seq: u64, at_us: u64, open: bool) -> Message {
    let why = (!open).then(|| "slide".to_owned());
    Message {
        header: Header {
            topic: GateSenses::TOPIC.into(),
            kind: Kind::Latest,
            enc: pai_bus::JSON.into(),
            type_name: Some(GateSenses::TYPE.into()),
            source: "gate".into(),
            boot: GATE.into(),
            seq,
            at_us,
            at_unix_ms: 10_000,
            expires_ms: Some(FRESH_US / 1_000),
            clock: Some(CLOCK.into()),
        },
        payload: serde_json::to_vec(&GateSenses {
            open,
            why,
            name: false,
        })
        .unwrap(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    }
}

/// The same of a gate that has begun again.
fn another(seq: u64, at_us: u64, open: bool) -> Message {
    let mut message = word(seq, at_us, open);
    message.header.boot = ANOTHER_GATE.into();
    message
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Revoke,
    Open,
    Read,
    Discard,
    Drop,
}

struct Fake {
    clock: Rc<Cell<u64>>,
    events: Rc<RefCell<Vec<(Event, u64)>>>,
    read_us: u64,
    count: usize,
    fail_read: bool,
    fail_discard: bool,
}

impl Capture for Fake {
    fn read(&mut self, into: &mut [i16]) -> io::Result<usize> {
        self.events
            .borrow_mut()
            .push((Event::Read, self.clock.get()));
        self.clock.set(self.clock.get() + self.read_us);
        if self.fail_read {
            return Err(io::Error::other("read failed"));
        }
        let count = into.len().min(self.count);
        into[..count].fill(100);
        Ok(count)
    }
    fn discard(&mut self) -> io::Result<()> {
        self.events
            .borrow_mut()
            .push((Event::Discard, self.clock.get()));
        if self.fail_discard {
            Err(io::Error::other("discard failed"))
        } else {
            Ok(())
        }
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.events
            .borrow_mut()
            .push((Event::Drop, self.clock.get()));
    }
}

struct Fixture {
    clock: Rc<Cell<u64>>,
    events: Rc<RefCell<Vec<(Event, u64)>>>,
    owner: CaptureOwner<Fake>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            clock: Rc::new(Cell::new(START)),
            events: Rc::new(RefCell::new(Vec::new())),
            owner: CaptureOwner::new(CLOCK.into(), Settings::default()),
        }
    }
    fn observe(&mut self, message: Message) -> io::Result<()> {
        self.owner.observe(&message, self.clock.get())
    }
    fn tick(
        &mut self,
        count: usize,
        open_us: u64,
        read_us: u64,
        fail_read: bool,
        fail_discard: bool,
    ) -> io::Result<Option<Emission>> {
        let clock = self.clock.clone();
        let events = self.events.clone();
        self.owner.tick(
            || clock.get(),
            || {
                events.borrow_mut().push((Event::Open, clock.get()));
                clock.set(clock.get() + open_us);
                Ok(Fake {
                    clock: clock.clone(),
                    events: events.clone(),
                    count,
                    read_us,
                    fail_read,
                    fail_discard,
                })
            },
            false,
        )
    }
    fn kinds(&self) -> Vec<Event> {
        self.events
            .borrow()
            .iter()
            .map(|(event, _)| *event)
            .collect()
    }
}

#[test]
fn only_exact_on_selects_the_new_boundary() {
    assert!(!enabled(None));
    assert!(!enabled(Some("off")));
    assert!(enabled(Some("on")));
    for value in ["", "ON", "true", " on", "NO-SLIDE", "no_slide", " no-slide"] {
        assert!(!enabled(Some(value)));
    }
}

/// `no-slide` selects the same boundary: the gate opens there as well.
#[test]
fn no_slide_selects_the_same_boundary() {
    assert!(enabled(Some("no-slide")));
}

#[test]
fn missing_and_denied_never_open_or_retry_a_capture() {
    let mut fixture = Fixture::new();
    for _ in 0..20 {
        assert!(fixture.tick(BLOCK, 0, 0, false, false).unwrap().is_none());
    }
    fixture.observe(word(1, START, false)).unwrap();
    for _ in 0..20 {
        assert!(fixture.tick(BLOCK, 0, 0, false, false).unwrap().is_none());
    }
    assert!(fixture.kinds().is_empty());
}

/// The word that waited in a queue has aged there: it opens nothing past its life, counted from when it
/// was said, and the next one goes on from there with the same capture.
#[test]
fn a_word_is_good_from_when_it_was_said_and_the_next_goes_on() {
    let mut fixture = Fixture::new();
    fixture.clock.set(START + FRESH_US - 1);
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(BLOCK, 0, 0, false, false).unwrap();
    assert!(fixture.owner.is_open());
    fixture.observe(word(2, START + 500_000, true)).unwrap();
    let later = START + 500_000 + FRESH_US;
    assert!(fixture.owner.maintain(later - 1).unwrap().is_some());
    assert_eq!(fixture.kinds(), [Event::Open, Event::Read], "one capture");
    assert!(fixture.owner.maintain(later).unwrap().is_none());
    assert!(!fixture.owner.is_open());
}

/// A gate on another clock (a scene's) is taken by when its word came.
#[test]
fn a_word_of_another_clock_counts_from_when_it_came() {
    let mut fixture = Fixture::new();
    let mut message = word(1, 5, true);
    message.header.clock = None;
    fixture.observe(message).unwrap();
    assert!(
        fixture
            .owner
            .maintain(START + FRESH_US - 1)
            .unwrap()
            .is_some()
    );
    assert!(fixture.owner.maintain(START + FRESH_US).unwrap().is_none());
}

#[test]
fn mute_discards_and_drops_before_another_read_or_reopen() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(BLOCK / 2, 0, 0, false, false).unwrap();
    fixture.clock.set(START + 10_000);
    fixture.observe(word(2, START + 10_000, false)).unwrap();
    assert!(!fixture.owner.is_open());
    assert_eq!(
        fixture.kinds(),
        [Event::Open, Event::Read, Event::Discard, Event::Drop]
    );
    assert!(fixture.tick(BLOCK, 0, 0, false, false).unwrap().is_none());
    fixture.clock.set(START + 20_000);
    fixture.observe(word(3, START + 20_000, true)).unwrap();
    let emission = fixture.tick(BLOCK, 0, 0, false, false).unwrap().unwrap();
    assert!(
        emission.heard.level.is_none(),
        "partial old block and listener window were discarded"
    );
    assert_eq!(fixture.kinds()[4..], [Event::Open, Event::Read]);
}

#[test]
fn a_word_that_runs_out_closes_without_waiting_for_sound() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(0, 0, 0, false, false).unwrap();
    fixture.clock.set(START + FRESH_US);
    assert!(
        fixture
            .owner
            .maintain(fixture.clock.get())
            .unwrap()
            .is_none()
    );
    assert_eq!(
        fixture.kinds(),
        [Event::Open, Event::Read, Event::Discard, Event::Drop]
    );
    assert_eq!(fixture.events.borrow().last().unwrap().1 - START, FRESH_US);
}

#[test]
fn slow_open_and_read_never_hand_over_expired_sound() {
    for (open_us, read_us, expected) in [
        (FRESH_US, 0, vec![Event::Open, Event::Discard, Event::Drop]),
        (
            0,
            FRESH_US,
            vec![Event::Open, Event::Read, Event::Discard, Event::Drop],
        ),
    ] {
        let mut fixture = Fixture::new();
        fixture.observe(word(1, START, true)).unwrap();
        assert!(
            fixture
                .tick(BLOCK, open_us, read_us, false, false)
                .unwrap()
                .is_none()
        );
        assert!(!fixture.owner.is_open());
        assert_eq!(fixture.kinds(), expected);
    }
}

#[test]
fn read_and_discard_failures_still_drop_the_actual_handle() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    assert!(fixture.tick(BLOCK, 0, 0, true, false).is_err());
    assert!(!fixture.owner.is_open());
    assert_eq!(
        fixture.kinds(),
        [Event::Open, Event::Read, Event::Discard, Event::Drop]
    );
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(BLOCK, 0, 0, false, true).unwrap();
    assert!(fixture.owner.invalidate().is_err());
    assert!(!fixture.owner.is_open());
    assert_eq!(
        fixture.kinds(),
        [Event::Open, Event::Read, Event::Discard, Event::Drop]
    );
}

#[test]
fn anything_but_a_fresh_word_of_the_gates_closes_an_open_handle() {
    let mutations: &[fn(&mut Message)] = &[
        |message| message.header.topic = "gate/hold".into(),
        |message| message.header.type_name = None,
        |message| message.header.seq = 1,
        |message| message.header.at_us += 1,
        |message| message.header.at_us = START - 1,
        |message| message.expired = true,
        |message| message.payload = b"{}".to_vec(),
        // Shut, and no reason said.
        |message| message.payload = br#"{"open":false}"#.to_vec(),
    ];
    for (which, mutate) in mutations.iter().enumerate() {
        let mut fixture = Fixture::new();
        fixture.observe(word(1, START, true)).unwrap();
        fixture.tick(BLOCK, 0, 0, false, false).unwrap();
        assert!(fixture.owner.is_open());
        let mut message = word(2, START, true);
        mutate(&mut message);
        assert!(fixture.observe(message).is_err(), "{which}");
        assert!(!fixture.owner.is_open(), "{which}");
    }
}

/// The word that never came may have been a shut: the capture ends, and the word after it opens
/// another. A word a second time, or a clock that goes back, opens nothing.
#[test]
fn a_missed_word_ends_the_capture_and_a_clock_that_goes_back_ends_all() {
    for told in [false, true] {
        let mut fixture = Fixture::new();
        fixture.observe(word(1, START, true)).unwrap();
        fixture.tick(BLOCK, 0, 0, false, false).unwrap();
        // By the bus's own count, or by the word's number alone.
        let mut after = word(3, START, true);
        after.gap = u64::from(told);
        fixture.observe(after).unwrap();
        assert!(!fixture.owner.is_open());
        fixture.tick(BLOCK, 0, 0, false, false).unwrap();
        assert!(fixture.owner.is_open());
        assert!(fixture.observe(word(3, START, true)).is_err());
        assert!(!fixture.owner.is_open());
        fixture.observe(word(4, START, true)).unwrap();
        fixture.tick(BLOCK, 0, 0, false, false).unwrap();
        assert!(fixture.owner.maintain(START - 1).is_err());
        assert!(!fixture.owner.is_open());
        assert!(fixture.observe(word(5, START, true)).is_err());
    }
}

/// A gate that began again ends the capture before its word opens another. What the one before it had
/// said earlier opens nothing.
#[test]
fn another_gate_closes_first_and_an_older_ones_word_opens_nothing() {
    let mut fixture = Fixture::new();
    fixture.observe(word(7, START, true)).unwrap();
    fixture.tick(BLOCK, 0, 0, false, false).unwrap();
    fixture.clock.set(START + 10);
    fixture.observe(another(1, START + 10, true)).unwrap();
    assert!(!fixture.owner.is_open());
    fixture.tick(BLOCK, 0, 0, false, false).unwrap();
    assert!(fixture.owner.is_open());
    assert!(fixture.observe(word(8, START + 5, true)).is_err());
    assert!(!fixture.owner.is_open());
    // The bus says so too, whatever the header has.
    fixture.observe(another(2, START + 10, true)).unwrap();
    fixture.tick(BLOCK, 0, 0, false, false).unwrap();
    let mut began_again = another(3, START + 10, true);
    began_again.publisher_restarted = true;
    fixture.observe(began_again).unwrap();
    assert!(!fixture.owner.is_open());
}

#[test]
fn listener_history_and_queued_metadata_do_not_cross_a_mute() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    let mut emission = None;
    for _ in 0..100 {
        emission = fixture.tick(BLOCK, 0, 0, false, false).unwrap();
    }
    assert!(fixture.owner.floor_db().is_some());
    let permit = emission.unwrap().permit;
    let publications = PublicationGate::default();
    publications.update(Some(permit), 0);
    assert!(publications.allows(permit, 0, START));
    let generation = publications.fence();
    assert!(!publications.allows(permit, 0, START));
    fixture.observe(word(2, START, false)).unwrap();
    assert!(fixture.owner.floor_db().is_none());
    fixture.observe(word(3, START, true)).unwrap();
    let next = fixture
        .tick(BLOCK, 0, 0, false, false)
        .unwrap()
        .unwrap()
        .permit;
    publications.update(Some(next), generation);
    assert!(!publications.allows(permit, generation, START));
    assert!(publications.allows(next, generation, START));
    assert!(!publications.allows(next, generation, next.until_us));
}

/// The owner says the same permission again on every tick, and whoever looks meanwhile never finds it gone.
#[test]
fn a_permission_said_again_is_there_all_the_while() {
    use std::sync::atomic::AtomicBool;
    let publication = PublicationGate::default();
    let permit = |more: u64| Permit {
        epoch: 1,
        until_us: START + 1 + more,
    };
    publication.update(Some(permit(0)), 0);
    let over = AtomicBool::new(false);
    let (looks, gone) = std::thread::scope(|threads| {
        let looking = threads.spawn(|| {
            let (mut looks, mut gone) = (0u64, 0u64);
            while !over.load(Ordering::Acquire) || looks == 0 {
                looks += 1;
                gone += u64::from(!publication.allows(permit(0), 0, START));
            }
            (looks, gone)
        });
        for more in 0..2_000_000 {
            publication.update(Some(permit(more)), 0);
        }
        over.store(true, Ordering::Release);
        looking.join().unwrap()
    });
    assert_eq!(gone, 0, "of {looks} looks");
    // It is gone at once when it is said to be, when another era begins, and once it was fenced.
    publication.update(None, 0);
    assert!(!publication.allows(permit(0), 0, START));
    publication.update(Some(permit(0)), 0);
    let next = Permit {
        epoch: 2,
        ..permit(0)
    };
    publication.update(Some(next), 0);
    assert!(!publication.allows(permit(0), 0, START));
    assert!(publication.allows(next, 0, START));
    let generation = publication.fence();
    publication.update(Some(next), 0);
    assert!(!publication.allows(next, 0, START) && !publication.allows(next, generation, START));
}

/// A gate that is stopped says shut and never comes back with the same number: each new one opens again,
/// however often that happens.
#[test]
fn a_gate_begun_again_many_times_opens_each_time() {
    let mut fixture = Fixture::new();
    for begun in 0..128u64 {
        let now = START + begun * 1_000_000;
        fixture.clock.set(now);
        for (seq, open) in [(1, true), (2, false)] {
            let mut message = word(seq, now, open);
            message.header.boot = format!("{begun:016x}");
            fixture.observe(message).unwrap();
            let heard = fixture.tick(BLOCK / 2, 0, 0, false, false).unwrap();
            assert!(heard.is_none());
            assert_eq!(fixture.owner.is_open(), open);
        }
    }
    assert!(!fixture.owner.gate.exhausted);
    let opened = fixture.kinds().into_iter();
    assert_eq!(opened.filter(|event| *event == Event::Open).count(), 128);
}

#[test]
fn a_counter_that_has_run_out_stays_shut() {
    let mut gate = SensesGate::new(CLOCK.into());
    gate.epoch = u64::MAX;
    gate.close();
    assert!(gate.permit(START).is_err());
    assert!(gate.observe(&word(1, START, true), START).is_err());
}

#[test]
fn a_receiver_fence_during_open_or_read_closes_before_handing_on_sound() {
    for during_open in [true, false] {
        let mut fixture = Fixture::new();
        fixture.observe(word(1, START, true)).unwrap();
        let clock = fixture.clock.clone();
        let events = fixture.events.clone();
        let result = fixture
            .owner
            .tick_while(
                || clock.get(),
                || {
                    events.borrow_mut().push((Event::Open, clock.get()));
                    if during_open {
                        clock.set(START + 1);
                    }
                    Ok(Fake {
                        clock: clock.clone(),
                        events: events.clone(),
                        count: BLOCK,
                        read_us: 1,
                        fail_read: false,
                        fail_discard: false,
                    })
                },
                false,
                || clock.get() == START,
            )
            .unwrap();
        assert!(result.is_none());
        assert!(!fixture.owner.is_open());
        let kinds = fixture.kinds();
        assert_eq!(kinds.last(), Some(&Event::Drop));
        assert_eq!(kinds.contains(&Event::Read), !during_open);
    }
}

#[test]
fn pcm_export_requires_a_complete_current_read_and_keeps_its_source_time() {
    for (allowed, count, read_us, fence_stays) in [
        (false, BLOCK, 1, true),
        (true, BLOCK / 2, 1, true),
        (true, BLOCK, FRESH_US, true),
        (true, BLOCK, 1, false),
        (true, BLOCK, 1, true),
    ] {
        let mut fixture = Fixture::new();
        fixture.observe(word(1, START, allowed)).unwrap();
        let clock = fixture.clock.clone();
        let events = fixture.events.clone();
        let mut handed = Vec::new();
        fixture
            .owner
            .tick_export_while(
                || clock.get(),
                || {
                    Ok(Fake {
                        clock: clock.clone(),
                        events: events.clone(),
                        read_us,
                        count,
                        fail_read: false,
                        fail_discard: false,
                    })
                },
                false,
                || fence_stays || clock.get() == START,
                |samples, permit, sequence, at_us| {
                    assert_eq!(samples, &[100; BLOCK]);
                    handed.push((permit, sequence, at_us));
                },
            )
            .unwrap();
        let valid = allowed && count == BLOCK && read_us < FRESH_US && fence_stays;
        assert_eq!(handed.len(), usize::from(valid));
        if valid {
            assert_eq!(handed[0].1, 0);
            assert_eq!(handed[0].2, START + read_us);
            assert!(handed[0].0.until_us <= START + FRESH_US);
            assert_eq!(fixture.owner.samples, [0; BLOCK]);
        }
    }
}

#[test]
fn pcm_partial_read_is_destroyed_by_mute_and_never_replayed_after_reopen() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    assert!(
        fixture
            .tick(BLOCK / 2, 0, 1, false, false)
            .unwrap()
            .is_none()
    );
    assert_eq!(fixture.owner.filled, BLOCK / 2);
    fixture.clock.set(START + 1);
    fixture.observe(word(2, START + 1, false)).unwrap();
    assert_eq!(fixture.owner.samples, [0; BLOCK]);
    assert_eq!(fixture.owner.filled, 0);
    let clock = fixture.clock.clone();
    let mut copies = 0;
    fixture
        .owner
        .tick_export_while(
            || clock.get(),
            || panic!("muted"),
            false,
            || true,
            |_, _, _, _| copies += 1,
        )
        .unwrap();
    assert_eq!(copies, 0);
    // Opened again, it begins with an empty partial block.
    fixture.clock.set(START + 2);
    fixture.observe(word(3, START + 2, true)).unwrap();
    assert!(
        fixture
            .tick(BLOCK / 2, 0, 1, false, false)
            .unwrap()
            .is_none()
    );
    assert_eq!(fixture.owner.filled, BLOCK / 2);
    let mut stamps = Vec::new();
    fixture
        .owner
        .tick_export_while(
            || clock.get(),
            || panic!("already open"),
            false,
            || true,
            |_, permit, sequence, at| stamps.push((permit, sequence, at)),
        )
        .unwrap();
    assert_eq!(stamps.len(), 1);
    assert_eq!(stamps[0].1, 1);
    assert!(stamps[0].2 >= START + 2);
}

#[test]
fn publication_is_revoked_before_driver_discard_even_on_internal_read_failure() {
    for fail_read in [false, true] {
        let mut fixture = Fixture::new();
        fixture.observe(word(1, START, true)).unwrap();
        let publication = std::sync::Arc::new(PublicationGate::default());
        let permit = fixture.owner.maintain(START).unwrap().unwrap();
        publication.update(Some(permit), 0);
        let gate = publication.clone();
        let events = fixture.events.clone();
        let clock = fixture.clock.clone();
        fixture.owner.before_close(move || {
            gate.update(None, 0);
            assert!(!gate.allows(permit, 0, clock.get()));
            events.borrow_mut().push((Event::Revoke, clock.get()));
        });
        let result = fixture.tick(BLOCK, 0, 1, fail_read, false);
        if fail_read {
            assert!(result.is_err());
        } else {
            assert!(result.unwrap().is_some());
            assert!(publication.allows(permit, 0, fixture.clock.get()));
            fixture.owner.invalidate().unwrap();
        }
        assert!(!publication.allows(permit, 0, fixture.clock.get()));
        let kinds = fixture.kinds();
        let discard = kinds
            .iter()
            .position(|event| *event == Event::Discard)
            .unwrap();
        assert_eq!(kinds[discard - 1], Event::Revoke);
    }
}

#[test]
fn closing_between_complete_blocks_leaves_one_sequence_gap_even_for_a_short_mute() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(BLOCK, 0, 1, false, false).unwrap().unwrap();
    // The first complete block used sequence zero; there is no partial PCM.
    assert_eq!(fixture.owner.sequence, 1);
    assert_eq!(fixture.owner.filled, 0);
    fixture.clock.set(START + 1);
    fixture.observe(word(2, START + 1, false)).unwrap();
    assert_eq!(fixture.owner.sequence, 2);
    for _ in 0..100 {
        fixture.owner.invalidate().unwrap();
        assert!(fixture.owner.maintain(START + 1).unwrap().is_none());
    }
    assert_eq!(fixture.owner.sequence, 2);
    fixture.clock.set(START + 2);
    fixture.observe(word(3, START + 2, true)).unwrap();
    let clock = fixture.clock.clone();
    let events = fixture.events.clone();
    let mut emitted = Vec::new();
    fixture
        .owner
        .tick_export_while(
            || clock.get(),
            || {
                Ok(Fake {
                    clock: clock.clone(),
                    events: events.clone(),
                    count: BLOCK,
                    read_us: 1,
                    fail_read: false,
                    fail_discard: false,
                })
            },
            false,
            || true,
            |_, _, sequence, _| emitted.push(sequence),
        )
        .unwrap()
        .unwrap();
    assert_eq!(emitted, [2]);
}

#[test]
fn read_failure_reserves_a_gap_and_sequence_exhaustion_still_drops_the_handle() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    assert!(fixture.tick(BLOCK, 0, 1, true, false).is_err());
    assert_eq!(fixture.owner.sequence, 1);
    assert!(!fixture.owner.is_open());
    fixture.owner.invalidate().unwrap();
    assert_eq!(fixture.owner.sequence, 1);

    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(BLOCK / 2, 0, 1, false, true).unwrap();
    fixture.owner.sequence = u64::MAX;
    assert!(fixture.owner.invalidate().is_err());
    assert!(!fixture.owner.is_open());
    assert_eq!(fixture.owner.filled, 0);
    assert_eq!(fixture.owner.samples, [0; BLOCK]);
    assert_eq!(fixture.owner.sequence, u64::MAX);
    assert_eq!(fixture.kinds().last(), Some(&Event::Drop));
    assert!(fixture.owner.maintain(START + 1).is_err());
    let clock = fixture.clock.clone();
    assert!(
        fixture
            .owner
            .tick(
                || clock.get(),
                || panic!("exhaustion must not reopen"),
                false
            )
            .is_err()
    );
}

/// Hearing's play (8142211080): the gate says open, and an opening lets the permission run out. That is
/// nobody's word. Touch's play (8142172793): no gate at all, or a slide nobody reads, is no wish either.
#[test]
fn not_permitted_takes_somebodys_word() {
    let said = |open, why: &str| {
        let mut gate = SensesGate::new(CLOCK.into());
        let mut message = word(1, START, open);
        if !open {
            message.payload =
                serde_json::to_vec(&serde_json::json!({"open": false, "why": why})).unwrap();
        }
        gate.observe(&message, START).unwrap();
        gate.word()
    };
    let words = |word, at| health_words(false, false, word, at);
    let later = START + 200_000;
    assert_eq!(words(said(true, ""), later), "microphone observed closed");
    for why in ["slide", "muted", "put_to_sleep"] {
        assert_eq!(
            words(said(false, why), later),
            RoomSound::SHUT_ON_PURPOSE,
            "{why}"
        );
    }
    for why in ["unknown", "slide_fault", "controls_gone"] {
        assert_eq!(
            words(said(false, why), later),
            RoomSound::SHUT_BY_GATE,
            "{why}"
        );
    }
    assert_eq!(words(None, START), RoomSound::SHUT_BY_GATE);
    let slide = said(false, "slide");
    assert_eq!(words(slide, START + FRESH_US), RoomSound::SHUT_BY_GATE);
    assert_eq!(
        health_words(false, true, slide, later),
        "microphone observed closed"
    );
}

#[test]
fn each_shut_of_an_open_microphone_says_why() {
    let mut fixture = Fixture::new();
    fixture.observe(word(1, START, true)).unwrap();
    fixture.tick(0, 0, 0, false, false).unwrap();
    assert_eq!(fixture.owner.shuts(), (0, ""));
    // Word 2 never came: it shuts, and opens again at once.
    fixture.clock.set(START + 1);
    fixture.observe(word(3, START + 1, true)).unwrap();
    assert_eq!(
        fixture.owner.shuts(),
        (1, "a word of the gate was missed, or the gate began anew")
    );
    fixture.tick(0, 0, 0, false, false).unwrap();
    fixture.clock.set(START + 2);
    fixture.observe(word(4, START + 2, false)).unwrap();
    assert_eq!(
        fixture.owner.shuts(),
        (2, "the gate shut the senses, on purpose")
    );
    // Shut already: no second shut.
    fixture.clock.set(START + 3);
    fixture.observe(word(5, START + 3, false)).unwrap();
    assert_eq!(fixture.owner.shuts().0, 2);
    fixture.clock.set(START + 4);
    fixture.observe(word(6, START + 4, true)).unwrap();
    fixture.tick(0, 0, 0, false, false).unwrap();
    fixture.clock.set(START + 4 + FRESH_US);
    fixture.owner.maintain(fixture.clock.get()).unwrap();
    assert_eq!(fixture.owner.shuts(), (3, "the gate's word ran out"));
    let now = fixture.clock.get();
    fixture.observe(word(7, now, true)).unwrap();
    assert!(fixture.tick(BLOCK, 0, 0, true, false).is_err());
    assert_eq!(fixture.owner.shuts(), (4, "reading it failed: read failed"));
}
