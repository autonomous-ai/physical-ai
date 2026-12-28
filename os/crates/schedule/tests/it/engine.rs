use pai_msgs::{ClockStamp, ScheduleDue};
use pai_schedule::{
    engine::{Engine, MAX_ITEMS, Persistence},
    protocol::{Asker, Guard, MAX_REPLY_BYTES, Request},
    time::{ClockSample, When},
};
use serde_json::{Value, json};
use std::{
    io,
    sync::{Arc, Mutex},
};

const STORE: &str = "0123456789abcdef0123456789abcdef";
const WALL: i64 = 1_791_964_800_000;

#[derive(Default)]
struct Data {
    bytes: Option<Vec<u8>>,
    fail: bool,
    after_commit: bool,
    writes: usize,
}
#[derive(Clone, Default)]
struct Disk(Arc<Mutex<Data>>);
impl Persistence for Disk {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().bytes.clone())
    }
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        if state.fail {
            state.fail = false;
            return Err(io::Error::other("injected disk failure"));
        }
        state.bytes = Some(bytes.into());
        state.writes += 1;
        if state.after_commit {
            state.after_commit = false;
            return Err(io::Error::other("injected directory sync failure"));
        }
        Ok(())
    }
}
fn now(ms: u64) -> ClockSample {
    ClockSample {
        unix_ms: WALL + ms as i64,
        boot_ms: ms,
        boot_id: "boot-a".into(),
        wall_trusted: true,
    }
}
fn open(disk: Disk, at: &ClockSample) -> Engine<Disk> {
    Engine::open(disk, "Etc/UTC", at, STORE).unwrap()
}
fn guard(engine: &Engine<Disk>) -> Guard {
    Guard {
        store_id: engine.store_id().into(),
        revision: engine.revision(),
        request_id: format!("r{}", engine.revision()),
    }
}
fn set(engine: &mut Engine<Disk>, at: &ClockSample, seconds: u64) -> Value {
    engine.tick(at).unwrap();
    engine
        .answer(
            Request::Set {
                wake: false,
                remind: false,
                person: None,
                guard: guard(engine),
                text: "Call Maria".into(),
                when: When::After { seconds },
            },
            at,
        )
        .unwrap()
}
fn create(engine: &mut Engine<Disk>, at: &ClockSample, when: When) -> Value {
    engine.tick(at).unwrap();
    engine
        .answer(
            Request::Set {
                wake: false,
                remind: false,
                person: None,
                guard: guard(engine),
                text: "Check the calendar".into(),
                when,
            },
            at,
        )
        .unwrap()
}
fn get(engine: &mut Engine<Disk>, at: &ClockSample, id: u64) -> Value {
    engine.answer(Request::Get { id }, at).unwrap()["item"].clone()
}
fn due(engine: &Engine<Disk>, at: &ClockSample) -> ScheduleDue {
    engine.due(
        at,
        ClockStamp {
            clock_id: at.boot_id.clone(),
            at_us: at.boot_ms * 1000,
            sequence: 1,
        },
        true,
    )
}
fn ack(engine: &mut Engine<Disk>, at: &ClockSample, id: u64, delivery: u64) -> Value {
    engine.tick(at).unwrap();
    engine
        .answer(
            Request::Ack {
                guard: guard(engine),
                id,
                delivery,
            },
            at,
        )
        .unwrap()
}

#[test]
fn a_new_store_is_empty_and_identified_before_any_request() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let status = e.answer(Request::Status {}, &now(0)).unwrap();
    assert_eq!(status["items"], 0);
    assert_eq!(status["store_id"], STORE);
    assert_eq!(disk.0.lock().unwrap().writes, 1);
}
#[test]
fn create_reopen_and_new_ids_preserve_the_committed_timer() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    assert_eq!(set(&mut e, &now(0), 600)["id"], 1);
    drop(e);
    let mut e = open(disk, &now(1000));
    assert_eq!(get(&mut e, &now(1000), 1)["remaining_ms"], 599_000);
    assert_eq!(set(&mut e, &now(1000), 20)["id"], 2);
}
#[test]
fn even_a_one_millisecond_overdue_restart_is_marked_late() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 1);
    drop(e);
    let mut e = open(disk, &now(1001));
    e.tick(&now(1001)).unwrap();
    let notice = due(&e, &now(1001)).oldest.unwrap();
    assert!(notice.late);
    assert_eq!(notice.late_by_ms, Some(1));
}
/// #7517: the owner's Update now restarts the lamp's parts for about a
/// minute. A timer due in that minute is kept pending through the restart
/// and found when the owner opens again, marked late by the restart only,
/// so it is said as soon as the lamp is back.
#[test]
fn a_timer_due_while_an_update_restarts_the_lamp_is_kept_and_said_late_after() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    // A 30 s timer; the update stops the owner at 20 s.
    set(&mut e, &now(0), 30);
    drop(e);
    // Back 70 s later, at 90 s: 60 s past due.
    let back = now(90_000);
    let mut e = open(disk, &back);
    e.tick(&back).unwrap();
    let notice = due(&e, &back).oldest.expect("still pending");
    assert!(notice.late);
    assert_eq!(notice.late_by_ms, Some(60_000));
}
#[test]
fn exact_due_time_is_pending_without_lateness() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 1);
    e.tick(&now(1000)).unwrap();
    let notice = due(&e, &now(1000)).oldest.unwrap();
    assert!(!notice.late);
    assert_eq!(notice.late_by_ms, Some(0));
}
#[test]
fn ordinary_poll_jitter_is_reported_but_does_not_make_a_spoken_late_claim() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 1);
    e.tick(&now(1050)).unwrap();
    assert!(!due(&e, &now(2000)).oldest.unwrap().late);
    assert!(due(&e, &now(2001)).oldest.unwrap().late);
}
#[test]
fn absent_voice_neither_consumes_due_nor_rewrites_the_store_on_every_tick() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 1);
    e.tick(&now(1000)).unwrap();
    let writes = disk.0.lock().unwrap().writes;
    for t in 2..102 {
        e.tick(&now(t * 1000)).unwrap();
        let notice = due(&e, &now(t * 1000)).oldest.unwrap();
        assert_eq!((notice.id, notice.delivery), (1, 1));
    }
    assert_eq!(disk.0.lock().unwrap().writes, writes);
}
/// On the phone only the sound comes. That ends a timer. What somebody wanted to be told of in a minute is still owed, as it
/// is for a time by the clock, also after the program began again.
#[test]
fn a_ring_ends_a_timer_and_never_what_they_wanted_to_be_told_of() {
    for remind in [false, true] {
        let disk = Disk::default();
        let mut e = open(disk.clone(), &now(0));
        e.answer(
            Request::Set {
                wake: false,
                remind,
                person: None,
                guard: guard(&e),
                text: "Call Ana".into(),
                when: When::After { seconds: 60 },
            },
            &now(0),
        )
        .unwrap();
        let view = get(&mut e, &now(0), 1);
        let kind = if remind { "reminder" } else { "timer" };
        assert_eq!(view["kind"], kind, "{view}");
        assert_eq!(view["from_now"] == true, remind, "{view}");
        let at = now(60_000);
        e.tick(&at).unwrap();
        let words = due(&e, &at).oldest.unwrap().words.unwrap();
        assert_eq!(json!(words.kind), kind);
        let rung = Request::Rung {
            guard: guard(&e),
            id: 1,
            delivery: 1,
        };
        e.answer(rung, &at).unwrap();
        drop(e);
        let mut e = open(disk, &at);
        e.tick(&at).unwrap();
        assert_eq!(due(&e, &at).pending, u32::from(remind));
        if remind {
            let heard = Request::Ack {
                guard: guard(&e),
                id: 1,
                delivery: 1,
            };
            e.answer(heard, &at).unwrap();
            assert_eq!(due(&e, &at).pending, 0);
        }
    }
}

#[test]
fn a_ring_cannot_settle_a_wake_call_or_a_snoozed_occurrence() {
    for wake in [false, true] {
        let mut e = open(Disk::default(), &now(0));
        e.answer(
            Request::Set {
                wake,
                remind: false,
                person: None,
                guard: guard(&e),
                text: "Train".into(),
                when: When::At {
                    time: "00:01".into(),
                    day: None,
                    zone: None,
                    fold: None,
                },
            },
            &now(0),
        )
        .unwrap();
        let deadline = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
        let at = now((deadline - WALL) as u64);
        e.tick(&at).unwrap();
        let heard = Request::Rung {
            guard: guard(&e),
            id: 1,
            delivery: 1,
        };
        assert_eq!(e.answer(heard.clone(), &at).is_err(), wake);
        assert_eq!(due(&e, &at).pending, 1);
        e.answer(
            Request::Snooze {
                asker: None,
                guard: guard(&e),
                id: 1,
                delivery: 1,
                seconds: 300,
            },
            &at,
        )
        .unwrap();
        assert!(e.answer(heard, &at).is_err());
        let later = now(at.boot_ms + 300_000);
        e.tick(&later).unwrap();
        assert_eq!(due(&e, &later).oldest.unwrap().delivery, 2);
        e.answer(
            Request::Cancel {
                asker: None,
                guard: guard(&e),
                id: 1,
            },
            &later,
        )
        .unwrap();
        assert_eq!(due(&e, &later).pending, 0);
        assert!(due(&e, &later).told.is_empty());
    }
}

#[test]
fn a_phone_call_does_not_hide_the_next_alert_or_consume_a_reminders_words() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::At {
            time: "00:01".into(),
            day: None,
            zone: None,
            fold: None,
        },
    );
    let deadline = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    let at = now((deadline - WALL) as u64);
    e.tick(&at).unwrap();
    let heard = Request::Rung {
        guard: guard(&e),
        id: 1,
        delivery: 1,
    };
    let receipt = e.answer(heard.clone(), &at).unwrap();
    assert_eq!(receipt["rung"], true);
    let mut e = open(disk.clone(), &at);
    assert_eq!(e.answer(heard, &at).unwrap(), receipt);
    assert!(due(&e, &at).told.is_empty());
    set(&mut e, &at, 1);
    // Whoever reads the notice alone knows that its words are held, after a restart too.
    let held = due(&e, &at).oldest.unwrap();
    assert!(held.rang && held.words.is_some());
    let later = now(at.boot_ms + 1000);
    e.tick(&later).unwrap();
    let fresh = due(&e, &later).oldest.unwrap();
    assert_eq!((fresh.id, fresh.rang), (2, false));
    let timer = Request::Rung {
        guard: guard(&e),
        id: 2,
        delivery: 1,
    };
    e.answer(timer.clone(), &later).unwrap();
    let mut e = open(disk, &later);
    assert_eq!(e.answer(timer, &later).unwrap()["rung"], true);
    let state = due(&e, &later);
    assert_eq!(state.oldest.unwrap().id, 1);
    assert_eq!(state.told.len(), 1);
    assert!(state.told[0].ring_only);
    ack(&mut e, &later, 1, 1);
    let state = due(&e, &later);
    assert_eq!(state.pending, 0);
    assert_eq!(state.told.len(), 2);
    assert!(!state.told[1].ring_only);
}

#[test]
fn due_items_are_oldest_first_and_ack_does_not_consume_its_neighbours() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 3);
    set(&mut e, &now(0), 1);
    set(&mut e, &now(0), 2);
    e.tick(&now(5000)).unwrap();
    assert_eq!(due(&e, &now(5000)).pending, 3);
    assert!(due(&e, &now(5000)).told.is_empty());
    for id in [2, 3, 1] {
        assert_eq!(due(&e, &now(5000)).oldest.unwrap().id, id);
        let words = due(&e, &now(5000)).oldest.unwrap().words.unwrap();
        ack(&mut e, &now(5000), id, 1);
        let after = due(&e, &now(5000));
        let last = after.told.last().unwrap();
        assert_eq!(last.words, words);
        assert_eq!(
            (last.id, last.delivery, last.said_unix_ms),
            (id, 1, now(5000).unix_ms)
        );
    }
    let after = due(&e, &now(5000));
    assert_eq!(
        after.told.iter().map(|d| d.id).collect::<Vec<_>>(),
        [2, 3, 1]
    );
    assert_eq!(e.counts(&now(5000)), (0, 0, 0));
}
#[test]
fn ack_requires_the_current_pending_delivery() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 1);
    let r = Request::Ack {
        guard: guard(&e),
        id: 1,
        delivery: 1,
    };
    assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "stale_delivery");
    e.tick(&now(1000)).unwrap();
    let r = Request::Ack {
        guard: guard(&e),
        id: 1,
        delivery: 2,
    };
    assert_eq!(e.answer(r, &now(1000)).unwrap_err().code, "stale_delivery");
    assert_eq!(e.counts(&now(1000)), (1, 1, 0));
}
#[test]
fn cancelling_before_or_after_due_removes_only_the_named_item() {
    for elapsed in [0, 2000] {
        let mut e = open(Disk::default(), &now(0));
        set(&mut e, &now(0), 1);
        set(&mut e, &now(0), 3);
        e.tick(&now(elapsed)).unwrap();
        let r = Request::Cancel {
            asker: None,
            guard: guard(&e),
            id: 1,
        };
        assert_eq!(e.answer(r, &now(elapsed)).unwrap()["cancelled"], true);
        e.tick(&now(4000)).unwrap();
        assert_eq!(due(&e, &now(4000)).oldest.unwrap().id, 2);
    }
}
#[test]
fn a_lost_create_reply_is_replayed_after_restart_without_a_second_timer() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: "Tea".into(),
        when: When::After { seconds: 1 },
    };
    let original = e.answer(r.clone(), &now(0)).unwrap();
    drop(e);
    let mut e = open(disk, &now(2000));
    assert_eq!(e.answer(r, &now(2000)).unwrap(), original);
    assert_eq!(e.counts(&now(2000)), (1, 1, 0));
}
#[test]
fn changing_the_payload_of_a_retried_guard_is_a_conflict() {
    let mut e = open(Disk::default(), &now(0));
    let old = guard(&e);
    set(&mut e, &now(0), 10);
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: old,
        text: "Different".into(),
        when: When::After { seconds: 10 },
    };
    assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "conflict");
    assert_eq!(e.counts(&now(0)).0, 1);
}
#[test]
fn an_old_retry_after_another_mutation_cannot_recreate_a_cancelled_timer() {
    let mut e = open(Disk::default(), &now(0));
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: "Tea".into(),
        when: When::After { seconds: 10 },
    };
    e.answer(r.clone(), &now(0)).unwrap();
    let cancel = Request::Cancel {
        asker: None,
        guard: guard(&e),
        id: 1,
    };
    e.answer(cancel, &now(0)).unwrap();
    assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "conflict");
    assert_eq!(e.counts(&now(0)).0, 0);
}
#[test]
fn automatic_due_updates_preserve_the_last_mutation_receipt() {
    let mut e = open(Disk::default(), &now(0));
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: "Tea".into(),
        when: When::After { seconds: 1 },
    };
    let first = e.answer(r.clone(), &now(0)).unwrap();
    e.tick(&now(2000)).unwrap();
    assert_eq!(e.answer(r, &now(2000)).unwrap(), first);
}

fn skip(e: &Engine<Disk>, day: &str, through: Option<&str>, time: Option<&str>) -> Request {
    Request::Skip {
        restore: false,
        guard: guard(e),
        id: 1,
        day: day.into(),
        through: through.map(str::to_owned),
        time: time.map(str::to_owned),
        asker: None,
    }
}

#[test]
fn one_impossible_skip_is_kept_unread_and_another_timer_still_rings() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    set(&mut e, &now(0), 60);
    drop(e);
    let mut data: Value = serde_json::from_slice(&disk.load().unwrap().unwrap()).unwrap();
    // There is no representable day after this valid calendar date.
    data["items"][0]["skipped"] = json!([{"from":"2026-10-14","through":"9999-12-31"}]);
    let original = data["items"][0].clone();
    disk.0.lock().unwrap().bytes = Some(serde_json::to_vec(&data).unwrap());
    let mut e = open(disk.clone(), &now(0));
    assert_eq!(e.unread(), 1);
    assert_eq!(e.next().items.len(), 1);
    e.tick(&now(60_000)).unwrap();
    assert_eq!(due(&e, &now(60_000)).oldest.unwrap().id, 2);
    ack(&mut e, &now(60_000), 2, 1);
    let saved: Value = serde_json::from_slice(&disk.load().unwrap().unwrap()).unwrap();
    assert_eq!(saved["items"][0], original);
}

#[test]
fn skip_tomorrow_keeps_today_survives_restart_and_resumes_after_the_gap() {
    const H: u64 = 3_600_000;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let request = skip(&e, "tomorrow", Some("friday"), None);
    let saved = e.answer(request.clone(), &now(0)).unwrap();
    assert_eq!(saved["delivery"], 1, "{saved}");
    drop(e);
    let mut e = open(disk.clone(), &now(0));
    assert_eq!(e.answer(request, &now(0)).unwrap(), saved);
    assert_eq!(
        e.next().items[0].left_out,
        ["Thursday 2026-10-15 through Friday 2026-10-16"]
    );
    e.tick(&now(H)).unwrap();
    assert_eq!(due(&e, &now(H)).oldest.unwrap().delivery, 1);
    ack(&mut e, &now(H), 1, 1);
    drop(e);
    let mut e = open(disk, &now(25 * H));
    for hour in [25, 49, 72] {
        e.tick(&now(hour * H)).unwrap();
        assert!(due(&e, &now(hour * H)).oldest.is_none());
    }
    let sat = now(73 * H);
    e.tick(&sat).unwrap();
    assert_eq!(due(&e, &sat).oldest.unwrap().delivery, 2);
    ack(&mut e, &sat, 1, 2);
    let resumed = get(&mut e, &sat, 1);
    assert!(resumed.get("skipped").is_none());
    assert_eq!(resumed["due_unix_ms"], WALL + 97 * H as i64);
}

#[test]
fn skip_next_during_a_delivery_retires_only_that_delivery_and_keeps_the_interval() {
    let mut e = open(Disk::default(), &now(0));
    e.allow_every(true);
    create(
        &mut e,
        &now(0),
        When::Every {
            minutes: Some(30),
            hours: None,
            from: None,
            to: None,
            zone: None,
        },
    );
    let first = now(1800000);
    e.tick(&first).unwrap();
    assert_eq!(due(&e, &first).oldest.unwrap().delivery, 1);
    let req = skip(&e, "next", None, None);
    let one = e.answer(req, &first).unwrap();
    assert_eq!(one["skipped"][0]["time"], "08:30", "{one}");
    assert_eq!(one["due_unix_ms"], WALL + 3600000);
    assert!(due(&e, &first).oldest.is_none());
    let req = skip(&e, "today", None, Some("09:30"));
    e.answer(req, &first).unwrap();
    let nine = now(3600000);
    e.tick(&nine).unwrap();
    assert_eq!(due(&e, &nine).oldest.unwrap().delivery, 2);
    ack(&mut e, &nine, 1, 2);
    assert_eq!(get(&mut e, &nine, 1)["due_unix_ms"], WALL + 7200000);
}

#[test]
fn skip_during_a_long_absence_never_becomes_the_latest_due_reminder() {
    const H: u64 = 3_600_000;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let req = skip(&e, "tomorrow", Some("friday"), None);
    e.answer(req, &now(0)).unwrap();
    drop(e);
    let friday = now(50 * H);
    let mut e = open(disk, &friday);
    e.tick(&friday).unwrap();
    let pending = get(&mut e, &friday, 1);
    assert_eq!(pending["due_unix_ms"], WALL + H as i64);
    ack(&mut e, &friday, 1, 1);
    assert_eq!(get(&mut e, &friday, 1)["due_unix_ms"], WALL + 73 * H as i64);
}

#[test]
fn skip_today_takes_a_snooze_and_preserves_the_series_and_a_future_skip() {
    const H: u64 = 3600000;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    e.tick(&now(H)).unwrap();
    e.answer(
        Request::Snooze {
            asker: None,
            guard: guard(&e),
            id: 1,
            delivery: 1,
            seconds: 300,
        },
        &now(H),
    )
    .unwrap();
    let at = now(H + 60000);
    let tomorrow = skip(&e, "tomorrow", None, None);
    let saved = e.answer(tomorrow, &at).unwrap();
    assert_eq!(saved["delivery"], 2);
    assert_eq!(saved["due_unix_ms"], WALL + 3900000);
    let today = skip(&e, "today", None, None);
    let saved = e.answer(today, &at).unwrap();
    assert_eq!(saved["delivery"], 3);
    assert_eq!(saved["due_unix_ms"], WALL + 49 * H as i64);
    drop(e);
    let mut e = open(disk, &now(H + 300000));
    for ms in [H + 300000, 25 * H] {
        e.tick(&now(ms)).unwrap();
        assert!(due(&e, &now(ms)).oldest.is_none());
    }
    e.tick(&now(49 * H)).unwrap();
    assert_eq!(due(&e, &now(49 * H)).oldest.unwrap().delivery, 3);
}

#[test]
fn skip_week_and_longer_keeps_the_local_clock_and_cadence() {
    let daily = When::Daily {
        time: "09:00".into(),
        zone: Some("America/New_York".into()),
    };
    for (when, day, through, expected) in [
        (daily.clone(), "this_week", None, "2026-10-19T09:00"),
        (daily, "today", Some("2026-11-01"), "2026-11-02T09:00"),
        (
            When::Every {
                minutes: Some(17),
                hours: None,
                from: None,
                to: None,
                zone: None,
            },
            "today",
            None,
            "2026-10-15T00:09",
        ),
        (
            When::Every {
                minutes: Some(45),
                hours: None,
                from: Some("22:00".into()),
                to: Some("02:00".into()),
                zone: None,
            },
            "today",
            None,
            "2026-10-15T00:15",
        ),
    ] {
        let mut e = open(Disk::default(), &now(0));
        e.allow_every(true);
        create(&mut e, &now(0), when);
        let req = skip(&e, day, through, None);
        let saved = e.answer(req, &now(0)).unwrap();
        assert!(
            saved["local"].as_str().unwrap().starts_with(expected),
            "{saved}"
        );
    }
}

#[test]
fn a_lost_recurring_ack_receipt_cannot_ack_the_next_occurrence_after_restart() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let first = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    let mut at = now(1000);
    at.unix_ms = first + 2 * 86_400_000;
    e.tick(&at).unwrap();
    let request = Request::Ack {
        guard: guard(&e),
        id: 1,
        delivery: 1,
    };
    let receipt = e.answer(request.clone(), &at).unwrap();
    drop(e);
    // A day on, the next occurrence is due (the ack stepped to the one still
    // ahead, #811); the replayed request must not acknowledge it.
    at.boot_ms += 1000;
    at.unix_ms += 86_400_000;
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).oldest.unwrap().delivery, 2);
    assert_eq!(e.answer(request, &at).unwrap(), receipt);
    let state = due(&e, &at);
    assert_eq!(state.oldest.unwrap().delivery, 2);
    assert_eq!(state.told.len(), 1);
    assert_eq!(state.told[0].delivery, 1);
    assert_eq!(state.told[0].words.kind, pai_msgs::ScheduledKind::Reminder);
}

#[test]
fn a_lost_snooze_receipt_does_not_extend_the_timer_after_restart() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 1);
    e.tick(&now(1000)).unwrap();
    let request = Request::Snooze {
        asker: None,
        guard: guard(&e),
        id: 1,
        delivery: 1,
        seconds: 10,
    };
    let receipt = e.answer(request.clone(), &now(1000)).unwrap();
    drop(e);
    let mut e = open(disk, &now(12000));
    e.tick(&now(12000)).unwrap();
    assert_eq!(due(&e, &now(12000)).oldest.unwrap().delivery, 2);
    assert_eq!(e.answer(request, &now(12000)).unwrap(), receipt);
    assert_eq!(
        due(&e, &now(12000)).oldest.unwrap().due_unix_ms,
        WALL + 11000
    );
}
#[test]
fn a_commit_error_before_write_stops_the_owner_and_does_not_announce_the_candidate() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    disk.0.lock().unwrap().fail = true;
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: "Tea".into(),
        when: When::After { seconds: 1 },
    };
    assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "storage");
    assert!(e.failed());
    assert!(!due(&e, &now(0)).ready);
    drop(e);
    assert_eq!(open(disk, &now(0)).counts(&now(0)).0, 0);
}
#[test]
fn a_commit_then_sync_error_recovers_the_receipt_without_duplicate_creation() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    disk.0.lock().unwrap().after_commit = true;
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: "Tea".into(),
        when: When::After { seconds: 1 },
    };
    assert!(e.answer(r.clone(), &now(0)).is_err());
    assert!(e.answer(Request::Status {}, &now(0)).is_err());
    drop(e);
    let mut e = open(disk, &now(0));
    assert_eq!(e.answer(r, &now(0)).unwrap()["id"], 1);
    assert_eq!(e.counts(&now(0)).0, 1);
}
#[test]
fn due_storage_failure_never_publishes_an_uncommitted_notice() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 1);
    disk.0.lock().unwrap().fail = true;
    assert!(e.tick(&now(1000)).is_err());
    assert!(due(&e, &now(1000)).oldest.is_none());
    drop(e);
    let mut e = open(disk, &now(2000));
    e.tick(&now(2000)).unwrap();
    assert!(due(&e, &now(2000)).oldest.is_some());
}
#[test]
fn pending_calendar_work_is_not_retracted_by_a_backwards_wall_clock() {
    let mut e = open(Disk::default(), &now(0));
    create(
        &mut e,
        &now(0),
        When::At {
            time: "00:01".into(),
            day: None,
            zone: None,
            fold: None,
        },
    );
    let due_at = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    let mut at = now(1000);
    at.unix_ms = due_at + 10;
    e.tick(&at).unwrap();
    at.boot_ms += 1;
    at.unix_ms = WALL - 86_400_000;
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).pending, 1);
    assert!(due(&e, &at).oldest.is_some());
}
#[test]
fn wall_clock_corrections_do_not_shorten_same_boot_elapsed_timers() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 600);
    let mut at = now(1000);
    at.unix_ms += 86_400_000;
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).pending, 0);
    at.wall_trusted = false;
    at.boot_ms = 600_000;
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).pending, 1);
}
#[test]
fn a_new_boot_waits_for_wall_trust_then_recovers_the_overdue_timer() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 1);
    drop(e);
    let mut at = now(5000);
    at.boot_id = "boot-b".into();
    at.boot_ms = 100;
    at.wall_trusted = false;
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    assert_eq!(e.counts(&at), (1, 0, 1));
    at.wall_trusted = true;
    e.tick(&at).unwrap();
    assert!(due(&e, &at).oldest.unwrap().late);
}
/// #811: the lamp has no battery clock, so after a reboot its wall clock is a
/// day behind until chrony sets it, and the product schedule trusts it only
/// once the kernel says so (`--kernel-clock`). In that window a daily
/// reminder neither falls due nor is lost, and nothing calendar-timed can be
/// made from the wrong date; once the clock is set it falls due once, then
/// waits for tomorrow.
#[test]
fn after_a_reboot_with_the_clock_a_day_behind_nothing_calendar_timed_acts_until_it_is_set() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let due_at = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    assert_eq!(due_at, WALL + 3_600_000);
    drop(e);

    // Rebooted ten seconds after the reminder's time, the clock a day back.
    let mut at = now(0);
    at.boot_id = "boot-b".into();
    at.boot_ms = 1_000;
    at.unix_ms = due_at + 10_000 - 86_400_000;
    at.wall_trusted = false;
    let mut e = open(disk, &at);
    for step in 0..70 {
        at.boot_ms += 1_000;
        at.unix_ms += 1_000;
        e.tick(&at).unwrap();
        assert_eq!(due(&e, &at).pending, 0, "{step} s after boot");
    }
    let made = e.answer(
        Request::Set {
            wake: false,
            remind: false,
            person: None,
            guard: guard(&e),
            text: "Tea".into(),
            when: When::At {
                time: "10:00".into(),
                day: None,
                zone: None,
                fold: None,
            },
        },
        &at,
    );
    assert_eq!(made.unwrap_err().code, "bad_time");

    // chrony sets it: the reminder falls due once, as late as it really is.
    at.boot_ms += 1_000;
    at.unix_ms = due_at + 81_000;
    at.wall_trusted = true;
    e.tick(&at).unwrap();
    let shown = due(&e, &at);
    assert_eq!(shown.pending, 1);
    assert!(shown.oldest.unwrap().late);
}

/// #811, the first builder's 13:21: after three days off, a daily reminder
/// is delivered once, at its newest missed occurrence and marked late, then
/// goes on to the next one still ahead. Nobody hears 'late' four times.
#[test]
fn after_three_days_off_a_daily_reminder_is_delivered_once_late_then_goes_on() {
    const DAY: i64 = 86_400_000;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let first = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    drop(e);

    // Off from before the first 09:00 until an hour after the fourth.
    let mut at = now(0);
    at.boot_id = "boot-b".into();
    at.boot_ms = 1_000;
    at.unix_ms = first + 3 * DAY + 3_600_000;
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    let shown = due(&e, &at);
    assert_eq!(shown.pending, 1);
    let oldest = shown.oldest.unwrap();
    assert!(oldest.late);
    let item = get(&mut e, &at, 1);
    assert_eq!(
        item["due_unix_ms"].as_i64(),
        Some(first + 3 * DAY),
        "the newest one"
    );
    ack(&mut e, &at, 1, oldest.delivery);

    // Nothing more today; tomorrow's comes on time.
    at.boot_ms += 60_000;
    at.unix_ms += 60_000;
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).pending, 0);
    assert_eq!(
        get(&mut e, &at, 1)["due_unix_ms"].as_i64(),
        Some(first + 4 * DAY)
    );
    at.boot_ms += 1_000;
    at.unix_ms = first + 4 * DAY;
    e.tick(&at).unwrap();
    let shown = due(&e, &at);
    assert_eq!(shown.pending, 1);
    assert!(!shown.oldest.unwrap().late);
}

/// The third's review of #1046: the oldest pending notice is chosen by the
/// occurrence each stands for. A daily missed for three days is due at its
/// newest 09:00, so a one-off that fell due an hour before that comes first.
#[test]
fn after_time_off_the_oldest_notice_is_chosen_by_the_occurrence_shown() {
    const DAY: i64 = 86_400_000;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let first = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    // A one-off at 08:00 three days on: an hour before the newest 09:00.
    let mut later = now(1_000);
    later.unix_ms = first + 3 * DAY - 3_600_000 - 60_000;
    // At a clock time: a one-minute timer an hour and a half late is too
    // late to ring (#5258); a reminder is not.
    let set = create(
        &mut e,
        &later,
        When::At {
            time: "08:00".into(),
            day: None,
            zone: None,
            fold: None,
        },
    );
    assert_eq!(set["id"], 2);
    drop(e);
    let mut at = now(0);
    at.boot_id = "boot-b".into();
    at.boot_ms = 1_000;
    at.unix_ms = first + 3 * DAY + 1_800_000;
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    let shown = due(&e, &at);
    assert_eq!(shown.pending, 2);
    assert_eq!(shown.oldest.unwrap().id, 2, "the one-off fell due first");
}

/// After a power cut with no network it doesn't know the time of day, and counts all the same. Once it knows, the timer has its
/// real time, also for another boot.
#[test]
fn a_timer_is_counted_without_the_time_of_day_and_gets_its_real_one() {
    let disk = Disk::default();
    let mut at = now(0);
    at.wall_trusted = false;
    let mut e = open(disk.clone(), &at);
    let ask = |e: &Engine<Disk>, when| Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(e),
        text: "Tea".into(),
        when,
    };
    let clock = When::Daily {
        time: "09:00".into(),
        zone: None,
    };
    let request = ask(&e, clock);
    assert_eq!(e.answer(request, &at).unwrap_err().code, "bad_time");
    let request = ask(&e, When::After { seconds: 600 });
    assert_eq!(e.answer(request, &at).unwrap()["ok"], true);
    // The network is back a minute later, and it is three hours later than it thought.
    let mut known = now(60_000);
    known.unix_ms += 3 * HOUR as i64;
    e.tick(&known).unwrap();
    let item = get(&mut e, &known, 1);
    assert_eq!(item["remaining_ms"], 540_000);
    let due_ms = known.unix_ms + 540_000;
    assert_eq!(item["due_unix_ms"], due_ms);
    assert_eq!(e.next().items[0].set_unix_ms, due_ms - 600_000);
    // Known, it is written once and left alone.
    let revision = e.revision();
    known.boot_ms += 1_000;
    known.unix_ms += 1_500;
    assert!(!e.tick(&known).unwrap());
    assert_eq!(e.revision(), revision);
    drop(e);
    let mut later = known.clone();
    later.boot_id = "boot-b".into();
    later.boot_ms = 1_000;
    later.unix_ms = due_ms;
    let mut e = open(disk, &later);
    e.tick(&later).unwrap();
    assert_eq!(due(&e, &later).oldest.unwrap().late_by_ms, Some(0));
}
/// The same when only `pai-schedule` begins again meanwhile, and of one put off.
#[test]
fn a_guessed_time_is_known_for_one_after_a_restart_and_of_a_snooze() {
    let disk = Disk::default();
    let mut at = now(0);
    at.wall_trusted = false;
    let mut e = open(disk.clone(), &at);
    set(&mut e, &at, 60);
    set(&mut e, &at, 7_200);
    at.boot_ms = 60_000;
    at.unix_ms += 60_000;
    e.tick(&at).unwrap();
    let snooze = Request::Snooze {
        guard: guard(&e),
        id: 1,
        delivery: 1,
        seconds: 300,
        asker: None,
    };
    assert_eq!(e.answer(snooze, &at).unwrap()["ok"], true);
    drop(e);
    // The same boot, a minute on, and it is eight hours later than it thought.
    let mut known = now(120_000);
    known.unix_ms += 8 * HOUR as i64;
    let mut e = open(disk.clone(), &known);
    e.tick(&known).unwrap();
    let dues = |e: &mut Engine<Disk>| -> Vec<i64> {
        let of = |id| get(e, &known, id)["due_unix_ms"].as_i64().unwrap() - known.unix_ms;
        [1, 2].map(of).to_vec()
    };
    assert_eq!(dues(&mut e), [240_000, 7_080_000]);
    drop(e);
    // Real by now, so another boot counts how late each is.
    let mut later = known.clone();
    later.boot_id = "boot-b".into();
    later.boot_ms = 1_000;
    later.unix_ms += 600_000;
    let mut e = open(disk, &later);
    e.tick(&later).unwrap();
    let late = due(&e, &later).oldest.unwrap();
    assert_eq!((late.id, late.late_by_ms), (1, Some(360_000)));
}

/// The power goes again before it knew the time: how long it was off nobody can say, so how late one is neither.
#[test]
fn a_guess_from_another_boot_is_never_told_as_how_late_it_is() {
    for snoozed in [false, true] {
        let disk = Disk::default();
        let mut at = now(0);
        at.wall_trusted = false;
        let mut e = open(disk.clone(), &at);
        set(&mut e, &at, 60);
        if snoozed {
            at.boot_ms = 60_000;
            at.unix_ms += 60_000;
            e.tick(&at).unwrap();
            let snooze = Request::Snooze {
                guard: guard(&e),
                id: 1,
                delivery: 1,
                seconds: 60,
                asker: None,
            };
            e.answer(snooze, &at).unwrap();
        }
        drop(e);
        let mut back = now(0);
        back.boot_id = "boot-b".into();
        back.boot_ms = 1_000;
        back.unix_ms += 8 * HOUR as i64;
        let mut e = open(disk.clone(), &back);
        e.tick(&back).unwrap();
        let late = due(&e, &back).oldest.unwrap();
        assert_eq!((late.late, late.late_by_ms), (true, None), "{snoozed}");
        let item = get(&mut e, &back, 1);
        assert_eq!(
            (&item["late"], &item["late_by_ms"]),
            (&json!(true), &Value::Null)
        );
        // Said, it is done like any other.
        ack(&mut e, &back, 1, late.delivery);
        assert_eq!(e.counts(&back), (0, 0, 0));
    }
}
#[test]
fn backward_elapsed_clock_or_boot_replacement_is_refused_within_one_owner() {
    let mut e = open(Disk::default(), &now(100));
    assert_eq!(e.tick(&now(99)).unwrap_err().code, "clock");
    let mut at = now(101);
    at.boot_id = "other".into();
    assert_eq!(e.tick(&at).unwrap_err().code, "clock");
}
/// Long downtime: the occurrences missed are not said one after another
/// (#811, the first builder's 13:21); the newest is said once, then the
/// repeat goes on from the next one still ahead.
#[test]
fn long_downtime_says_only_the_newest_missed_occurrence_once() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let first = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    drop(e);
    let mut at = now(1);
    at.unix_ms = first + 25 * 86_400_000;
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    let n = due(&e, &at).oldest.unwrap();
    assert_eq!(n.delivery, 1);
    assert_eq!(n.due_unix_ms, first + 25 * 86_400_000);
    assert!(n.late);
    ack(&mut e, &at, 1, 1);
    e.tick(&at).unwrap();
    assert!(due(&e, &at).oldest.is_none());
    assert_eq!(e.counts(&at).0, 1);
    assert_eq!(
        get(&mut e, &at, 1)["due_unix_ms"].as_i64(),
        Some(first + 26 * 86_400_000)
    );
}
#[test]
fn snoozing_invalidates_old_delivery_but_does_not_shift_the_repeat_anchor() {
    let mut e = open(Disk::default(), &now(0));
    create(
        &mut e,
        &now(0),
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    let first = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    let mut at = now(1000);
    at.unix_ms = first;
    e.tick(&at).unwrap();
    let r = Request::Snooze {
        asker: None,
        guard: guard(&e),
        id: 1,
        delivery: 1,
        seconds: 600,
    };
    e.answer(r, &at).unwrap();
    assert!(due(&e, &at).oldest.is_none());
    at.boot_ms += 600_000;
    at.unix_ms += 600_000;
    e.tick(&at).unwrap();
    let stale = Request::Ack {
        guard: guard(&e),
        id: 1,
        delivery: 1,
    };
    assert_eq!(e.answer(stale, &at).unwrap_err().code, "stale_delivery");
    ack(&mut e, &at, 1, 2);
    assert_eq!(get(&mut e, &at, 1)["due_unix_ms"], first + 86_400_000);
}
#[test]
fn snooze_requires_a_due_occurrence() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 60);
    let r = Request::Snooze {
        asker: None,
        guard: guard(&e),
        id: 1,
        delivery: 1,
        seconds: 1,
    };
    assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "stale_delivery");
}
#[test]
fn capacity_refuses_new_work_without_evicting_a_due_reminder() {
    let mut e = open(Disk::default(), &now(0));
    for _ in 0..MAX_ITEMS {
        set(&mut e, &now(0), 1);
    }
    e.tick(&now(2000)).unwrap();
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: "Extra".into(),
        when: When::After { seconds: 1 },
    };
    assert_eq!(e.answer(r, &now(2000)).unwrap_err().code, "full");
    assert_eq!(e.counts(&now(2000)), (128, 128, 0));
}
#[test]
fn removing_a_timer_frees_capacity_without_reusing_its_id() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 1);
    e.tick(&now(1000)).unwrap();
    ack(&mut e, &now(1000), 1, 1);
    assert_eq!(set(&mut e, &now(1000), 1)["id"], 2);
}
#[test]
fn wrong_store_or_invalid_request_identity_cannot_mutate() {
    for bad in [
        Guard {
            store_id: "fedcba9876543210fedcba9876543210".into(),
            revision: 0,
            request_id: "x".into(),
        },
        Guard {
            store_id: STORE.into(),
            revision: 0,
            request_id: "bad request".into(),
        },
    ] {
        let mut e = open(Disk::default(), &now(0));
        let r = Request::Set {
            wake: false,
            remind: false,
            person: None,
            guard: bad,
            text: "Tea".into(),
            when: When::After { seconds: 1 },
        };
        assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "bad_guard");
        assert_eq!(e.counts(&now(0)).0, 0);
    }
}
#[test]
fn text_is_unicode_preserving_and_never_silently_truncated() {
    let mut e = open(Disk::default(), &now(0));
    let text = "Nhắc tôi gọi Maria";
    let r = Request::Set {
        wake: false,
        remind: false,
        person: None,
        guard: guard(&e),
        text: text.into(),
        when: When::After { seconds: 1 },
    };
    e.answer(r, &now(0)).unwrap();
    assert_eq!(get(&mut e, &now(0), 1)["text"], text);
    for text in [" ".into(), "a\nb".into(), "a\0b".into(), "é".repeat(151)] {
        let r = Request::Set {
            wake: false,
            remind: false,
            person: None,
            guard: guard(&e),
            text,
            when: When::After { seconds: 1 },
        };
        assert_eq!(e.answer(r, &now(0)).unwrap_err().code, "bad_text");
    }
}
#[test]
fn paginated_listing_visits_each_item_once_without_mutation() {
    let mut e = open(Disk::default(), &now(0));
    for _ in 0..19 {
        set(&mut e, &now(0), 60);
    }
    let before = e.revision();
    let mut after_id = 0;
    let mut ids = Vec::new();
    loop {
        let page = e
            .answer(
                Request::List {
                    after_id,
                    limit: 8,
                    pending_only: false,
                },
                &now(0),
            )
            .unwrap();
        ids.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["id"].as_u64().unwrap()),
        );
        match page["next_after_id"].as_u64() {
            Some(id) => after_id = id,
            None => break,
        }
    }
    assert_eq!(ids, (1..=19).collect::<Vec<_>>());
    assert_eq!(e.revision(), before);
}
#[test]
fn pending_filter_and_page_bounds_are_explicit() {
    let mut e = open(Disk::default(), &now(0));
    set(&mut e, &now(0), 1);
    set(&mut e, &now(0), 10);
    let page = e
        .answer(
            Request::List {
                after_id: 0,
                limit: 8,
                pending_only: true,
            },
            &now(2000),
        )
        .unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    for limit in [0, 9, u16::MAX] {
        assert_eq!(
            e.answer(
                Request::List {
                    after_id: 0,
                    limit,
                    pending_only: false
                },
                &now(2000)
            )
            .unwrap_err()
            .code,
            "bad_request"
        );
    }
}
#[test]
fn maximum_text_and_repeat_metadata_fit_a_whole_list_reply() {
    let mut e = open(Disk::default(), &now(0));
    for _ in 0..8 {
        let mut g = guard(&e);
        g.request_id = "x".repeat(64);
        let r = Request::Set {
            wake: false,
            remind: false,
            person: None,
            guard: g,
            text: "\"".repeat(300),
            when: When::Weekly {
                weekday: pai_schedule::time::Weekday::Monday,
                time: "09:00".into(),
                zone: Some("America/Argentina/ComodRivadavia".into()),
            },
        };
        e.answer(r, &now(0)).unwrap();
    }
    let before = e.revision();
    let mut after_id = 0;
    let mut ids = Vec::new();
    loop {
        let page = e
            .answer(
                Request::List {
                    after_id,
                    limit: 8,
                    pending_only: false,
                },
                &now(0),
            )
            .unwrap();
        assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_REPLY_BYTES);
        let items = page["items"].as_array().unwrap();
        assert!(!items.is_empty());
        for item in items {
            assert_eq!(item["text"], "\"".repeat(300));
            assert_eq!(item["request_id"], "x".repeat(64));
            ids.push(item["id"].as_u64().unwrap());
        }
        match page["next_after_id"].as_u64() {
            Some(id) => {
                assert!(id > after_id);
                after_id = id;
            }
            None => break,
        }
    }
    assert_eq!(ids, (1..=8).collect::<Vec<_>>());
    assert_eq!(e.revision(), before);
}
#[test]
fn malformed_state_or_a_backend_without_set_aside_is_not_overwritten() {
    for bytes in [
        b"{cut".to_vec(),
        serde_json::to_vec(&json!({"schema":99})).unwrap(),
    ] {
        let disk = Disk::default();
        disk.0.lock().unwrap().bytes = Some(bytes.clone());
        assert!(Engine::open(disk.clone(), "Etc/UTC", &now(0), STORE).is_err());
        assert_eq!(disk.load().unwrap(), Some(bytes));
    }
}
#[test]
fn corrupt_persisted_item_ids_and_deadlines_fail_closed() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 1);
    drop(e);
    let original: Value = serde_json::from_slice(&disk.load().unwrap().unwrap()).unwrap();
    let mut variants = Vec::new();
    let mut v = original.clone();
    v["items"][0]["id"] = 0.into();
    variants.push(v);
    let mut v = original.clone();
    v["items"][0]["deadline"]["local"] = "incoherent".into();
    variants.push(v);
    let mut v = original.clone();
    v["next_id"] = 1.into();
    variants.push(v);
    let mut v = original;
    v["items"][0]["text"] = "".into();
    variants.push(v);
    for v in variants {
        let d = Disk::default();
        d.0.lock().unwrap().bytes = Some(serde_json::to_vec(&v).unwrap());
        assert!(Engine::open(d, "Etc/UTC", &now(0), STORE).is_err());
    }
}

/// #1505: a store as a later build writes it, with a field this build doesn't
/// know at its top and in a reminder. It opens with its revision kept: a field
/// added by a later build is passed over, as the same store without it is
/// read (Tests wrote it failing; Second's forward read makes it pass).
#[test]
fn a_store_from_a_later_build_is_read() {
    let disk = Disk::default();
    let mut engine = open(disk.clone(), &now(0));
    set(&mut engine, &now(0), 600);
    let revision = engine.revision();
    drop(engine);
    assert_eq!(open(disk.clone(), &now(1)).revision(), revision);
    let mut later: Value =
        serde_json::from_slice(disk.0.lock().unwrap().bytes.as_ref().unwrap()).unwrap();
    later["a_field_from_a_later_build"] = json!(true);
    later["items"][0]["a_field_from_a_later_build"] = json!(true);
    disk.0.lock().unwrap().bytes = Some(serde_json::to_vec(&later).unwrap());
    assert_eq!(open(disk, &now(2)).revision(), revision);
}

/// What setup does: a new link to the zone renamed over `localtime`.
fn point(root: &std::path::Path, name: &str) {
    let file = root.join("zoneinfo").join(name);
    if !file.exists() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, jiff_tzdb::get(name).unwrap().1).unwrap();
    }
    let link = root.join("localtime.new");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&file, &link).unwrap();
    std::fs::rename(&link, root.join("localtime")).unwrap();
}

/// #820: with `--zone system`, a reminder is set in the zone setup last
/// pointed the lamp at, without a restart: a daily 7:00 set in Ho Chi Minh
/// City, then one set after a re-setup to New York, each at its own 7:00.
/// The first keeps the zone it was set in.
#[test]
fn with_the_system_zone_a_new_reminder_follows_a_re_setup_and_an_old_one_keeps_its_own() {
    let root = tempfile::tempdir().unwrap();
    point(root.path(), "Asia/Ho_Chi_Minh");
    let system = pai_local_time::LocalTime::System(
        pai_local_time::SystemZone::open(
            root.path().join("localtime"),
            root.path().join("timezone"),
        )
        .unwrap(),
    );
    let at = now(0);
    let mut engine = Engine::open_following(Disk::default(), system, &at, STORE).unwrap();
    let status =
        |engine: &mut Engine<Disk>| engine.answer(Request::Status {}, &at).unwrap()["zone"].clone();
    assert_eq!(status(&mut engine), "Asia/Ho_Chi_Minh");
    let daily = || When::Daily {
        time: "07:00".into(),
        zone: None,
    };
    let saigon = create(&mut engine, &at, daily());
    assert!(
        saigon["local"]
            .as_str()
            .unwrap()
            .contains("T07:00:00+07:00[Asia/Ho_Chi_Minh]"),
        "{saigon}"
    );

    point(root.path(), "America/New_York");
    assert_eq!(status(&mut engine), "America/New_York");
    let new_york = create(&mut engine, &at, daily());
    let local = new_york["local"].as_str().unwrap();
    assert!(
        local.contains("T07:00:00-0") && local.ends_with("[America/New_York]"),
        "{new_york}"
    );
    let first = get(&mut engine, &at, saigon["id"].as_u64().unwrap());
    assert!(first.to_string().contains("Asia/Ho_Chi_Minh"), "{first}");
}

/// A system zone pointed at `name` in a folder of its own.
fn system_at(root: &std::path::Path, name: &str) -> pai_local_time::LocalTime {
    point(root, name);
    pai_local_time::LocalTime::System(
        pai_local_time::SystemZone::open(root.join("localtime"), root.join("timezone")).unwrap(),
    )
}

/// #1680: a zone in `zone.env` this build's time zone rules don't know (a
/// newer tzdb's) never stops the part. It falls back to the system's zone,
/// says so, and reminders still ring: one already set at the time it was set
/// for, in its own zone, and a new one with no zone at its time in the
/// system's (07:00 is 07:00 in Ho Chi Minh City).
#[test]
fn an_unknown_zone_falls_back_to_the_systems_and_reminders_still_ring() {
    let disk = Disk::default();
    let at = now(0);
    let mut paris = Engine::open(disk.clone(), "Europe/Paris", &at, STORE).unwrap();
    let daily = || When::Daily {
        time: "07:00".into(),
        zone: None,
    };
    let old = create(&mut paris, &at, daily());
    drop(paris);
    let root = tempfile::tempdir().unwrap();
    let system = system_at(root.path(), "Asia/Ho_Chi_Minh");
    let mut engine = Engine::open_with_system(
        disk,
        "Middle_Earth/Rivendell",
        || Ok(system),
        None,
        &at,
        STORE,
    )
    .expect("an unknown zone does not stop the part");
    assert_eq!(
        engine.zone_fallback(),
        Some(("Middle_Earth/Rivendell", "Asia/Ho_Chi_Minh"))
    );
    assert_eq!(
        engine.answer(Request::Status {}, &at).unwrap()["zone"],
        "Asia/Ho_Chi_Minh"
    );
    let new = create(&mut engine, &at, daily());
    assert!(
        new["local"]
            .as_str()
            .unwrap()
            .contains("T07:00:00+07:00[Asia/Ho_Chi_Minh]"),
        "{new}"
    );
    let id = old["id"].as_u64().unwrap();
    let kept = get(&mut engine, &at, id);
    assert_eq!(kept["local"], old["local"], "{kept}");
    let local = kept["local"].as_str().unwrap();
    assert!(
        local.contains("T07:00:00+0") && local.ends_with("[Europe/Paris]"),
        "{kept}"
    );
    // At its time it rings, and not a moment before.
    let due_at = old["due_unix_ms"].as_i64().unwrap();
    let before = now(u64::try_from(due_at - WALL - 1).unwrap());
    engine.tick(&before).unwrap();
    assert_eq!(get(&mut engine, &before, id)["state"], "scheduled");
    let ring = now(u64::try_from(due_at - WALL).unwrap());
    engine.tick(&ring).unwrap();
    assert_eq!(get(&mut engine, &ring, id)["state"], "pending");
}

/// #1680, the reviewer's P2 on #2066: setup points the system's zone at the
/// same name as `zone.env`'s, so a zone this build doesn't know (a newer
/// tzdb's America/Coyhaique, -03:00) has no system zone to fall back to.
/// The fallback is then the offset `zone.env` stored: "at 7 tomorrow" rings
/// at 07:00 at the lamp, not at 07:00 UTC (04:00 there).
#[test]
fn an_unknown_zone_falls_back_to_the_stored_utc_offset() {
    let at = now(0);
    let unreadable = || Err(io::Error::other("no system zone"));
    let mut engine = Engine::open_with_system(
        Disk::default(),
        "Middle_Earth/Rivendell",
        unreadable,
        Some(-180),
        &at,
        STORE,
    )
    .expect("an unknown zone does not stop the part");
    assert_eq!(
        engine.zone_fallback(),
        Some(("Middle_Earth/Rivendell", "Etc/GMT+3"))
    );
    for when in [
        When::At {
            time: "07:00".into(),
            day: Some("tomorrow".into()),
            zone: None,
            fold: None,
        },
        When::Daily {
            time: "07:00".into(),
            zone: None,
        },
    ] {
        let new = create(&mut engine, &at, when);
        assert!(
            new["local"]
                .as_str()
                .unwrap()
                .contains("T07:00:00-03:00[Etc/GMT+3]"),
            "{new}"
        );
    }
    // East of UTC too, and `--zone system` with an unreadable system zone.
    let engine =
        Engine::open_with_system(Disk::default(), "system", unreadable, Some(420), &at, STORE)
            .unwrap();
    assert_eq!(engine.zone_fallback(), Some(("system", "Etc/GMT-7")));
}

/// #1680: with no zone this build knows and no whole-hour offset stored,
/// the fallback is UTC, and a new reminder at a clock time with no zone of
/// its own is refused with a reason, since it would ring hours off; one in
/// minutes from now, or at a time in a named zone, is set. The same for
/// `--zone system` when the system's zone names no zone this build knows,
/// which was refused at start.
#[test]
fn with_no_known_zone_or_offset_a_clock_time_is_refused_and_minutes_still_work() {
    let at = now(0);
    let unreadable = || Err(io::Error::other("no system zone"));
    for offset in [None, Some(330)] {
        let mut engine = Engine::open_with_system(
            Disk::default(),
            "Middle_Earth/Rivendell",
            unreadable,
            offset,
            &at,
            STORE,
        )
        .expect("an unknown zone does not stop the part");
        assert_eq!(
            engine.zone_fallback(),
            Some(("Middle_Earth/Rivendell", "Etc/UTC"))
        );
        for when in [
            When::At {
                time: "07:00".into(),
                day: Some("tomorrow".into()),
                zone: None,
                fold: None,
            },
            When::Daily {
                time: "07:00".into(),
                zone: None,
            },
            When::Weekly {
                weekday: pai_schedule::time::Weekday::Monday,
                time: "07:00".into(),
                zone: None,
            },
        ] {
            engine.tick(&at).unwrap();
            let refused = engine
                .answer(
                    Request::Set {
                        wake: false,
                        remind: false,
                        person: None,
                        guard: guard(&engine),
                        text: "Call Maria".into(),
                        when,
                    },
                    &at,
                )
                .unwrap_err();
            assert_eq!(refused.code, "bad_time", "{offset:?}");
            assert!(refused.message.contains("clock time"), "{refused}");
        }
        let later = set(&mut engine, &at, 1_200);
        assert_eq!(later["due_unix_ms"], WALL + 1_200_000, "{later}");
        let named = create(
            &mut engine,
            &at,
            When::Daily {
                time: "07:00".into(),
                zone: Some("Asia/Ho_Chi_Minh".into()),
            },
        );
        assert!(
            named["local"]
                .as_str()
                .unwrap()
                .contains("T07:00:00+07:00[Asia/Ho_Chi_Minh]"),
            "{named}"
        );
    }
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("localtime"),
        jiff_tzdb::get("Asia/Ho_Chi_Minh").unwrap().1,
    )
    .unwrap();
    let nameless = pai_local_time::LocalTime::System(
        pai_local_time::SystemZone::open(
            root.path().join("localtime"),
            root.path().join("timezone"),
        )
        .unwrap(),
    );
    let engine = Engine::open_following(Disk::default(), nameless, &at, STORE)
        .expect("a system zone with no known name does not stop the part");
    assert_eq!(engine.zone_fallback(), Some(("system", "Etc/UTC")));
    let engine = Engine::open_with_system(Disk::default(), "system", unreadable, None, &at, STORE)
        .expect("an unreadable system zone does not stop the part");
    assert_eq!(engine.zone_fallback(), Some(("system", "Etc/UTC")));
    // A zone it knows is no fallback.
    let engine = Engine::open(Disk::default(), "Etc/UTC", &at, STORE).unwrap();
    assert_eq!(engine.zone_fallback(), None);
}

/// When an item was set (the person's call, 30 Oct: "when did I set that
/// reminder?"): `ListSet` says it, from the item's stored creation time, in
/// the lamp's zone, its day against now's. 14 Oct 23:30 UTC is 06:30 on 15
/// Oct in Ho Chi Minh City: the day is the lamp's, not UTC's. With now's
/// wall clock untrusted, the day is its date, never "today" on a guess.
/// `List` and `Get`, which the delivery ledger reads strictly, are as they
/// were.
#[test]
fn a_list_set_item_says_when_it_was_set_in_the_lamps_zone() {
    // WALL is 14 Oct 08:00 UTC; 23:30 UTC is 15.5 hours on.
    let at = now(15 * 3_600_000 + 1_800_000);
    let mut e = Engine::open(Disk::default(), "Asia/Ho_Chi_Minh", &at, STORE).unwrap();
    set(&mut e, &at, 86_400 * 3);
    let listed = |e: &mut Engine<Disk>, at: &ClockSample| {
        e.answer(
            Request::ListSet {
                asker: None,
                after_id: 0,
                limit: 8,
                pending_only: false,
            },
            at,
        )
        .unwrap()["items"][0]
            .clone()
    };
    let item = listed(&mut e, &at);
    assert_eq!(
        (item["set_local"].as_str(), item["set_day"].as_str()),
        (
            Some("2026-10-15T06:30:00+07:00[Asia/Ho_Chi_Minh]"),
            Some("today")
        ),
        "{item}"
    );
    let mut plain = item.as_object().unwrap().clone();
    plain.remove("set_local");
    plain.remove("set_day");
    // Set by no one: the room's (#8840), never who set it.
    assert_eq!(plain.remove("set_by_room"), Some(json!(true)));
    assert_eq!(
        plain.remove("set_unix_ms"),
        Some(json!(WALL + 15 * 3_600_000 + 1_800_000))
    );
    assert_eq!(Value::Object(plain), get(&mut e, &at, 1));
    let list = e
        .answer(
            Request::List {
                after_id: 0,
                limit: 8,
                pending_only: false,
            },
            &at,
        )
        .unwrap();
    assert!(list["items"][0].get("set_local").is_none(), "{list}");
    let day = |e: &mut Engine<Disk>, at: &ClockSample| listed(e, at)["set_day"].clone();
    assert_eq!(day(&mut e, &now(39 * 3_600_000 + 1_800_000)), "yesterday");
    assert_eq!(day(&mut e, &now(63 * 3_600_000 + 1_800_000)), "2026-10-15");
    let mut untrusted = now(64 * 3_600_000);
    untrusted.wall_trusted = false;
    assert_eq!(day(&mut e, &untrusted), "2026-10-15");
}

const ANN: &str = "p-0123456789abcdef";
const BO: &str = "p-fedcba9876543210";

/// A reminder `person` set, due at 08:10, 600 s after [`WALL`]: a
/// reminder, since every line sees the room's timers.
fn set_by(engine: &mut Engine<Disk>, at: &ClockSample, text: &str, person: Option<&str>) -> u64 {
    set_when(
        engine,
        at,
        text,
        person,
        When::At {
            time: "08:10".into(),
            day: None,
            zone: None,
            fold: None,
        },
    )
}
/// A timer `person` set, due 600 s from `at`.
fn timer_by(engine: &mut Engine<Disk>, at: &ClockSample, text: &str, person: Option<&str>) -> u64 {
    set_when(engine, at, text, person, When::After { seconds: 600 })
}
fn set_when(
    engine: &mut Engine<Disk>,
    at: &ClockSample,
    text: &str,
    person: Option<&str>,
    when: When,
) -> u64 {
    engine.tick(at).unwrap();
    engine
        .answer(
            Request::Set {
                wake: false,
                remind: false,
                guard: guard(engine),
                text: text.into(),
                when,
                person: person.map(str::to_owned),
            },
            at,
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap()
}
fn asker(person: Option<&str>, owner: bool) -> Asker {
    Asker {
        person: person.map(str::to_owned),
        owner,
    }
}
fn listed(engine: &mut Engine<Disk>, at: &ClockSample, asker: Option<Asker>) -> Vec<String> {
    let page = engine
        .answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker,
            },
            at,
        )
        .unwrap();
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["text"].as_str().unwrap().to_owned())
        .collect()
}

/// #4527's P2, the first builder's (a): each reminder keeps who set it; a
/// line hears only its own, and one set with nobody sure is the room's,
/// heard on every line (the first builder on #4710, 3 Nov 10:09). A request
/// with no asker (the app, the due reminder's own reads) sees them all.
#[test]
fn each_line_lists_only_the_reminders_it_set_and_every_line_hears_the_rooms() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    set_by(&mut e, &at, "Ann's pills", Some(ANN));
    set_by(&mut e, &at, "Bo's call", Some(BO));
    set_by(&mut e, &at, "Water the plant", None);
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(ANN), false))),
        ["Ann's pills", "Water the plant"]
    );
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(BO), false))),
        ["Bo's call", "Water the plant"]
    );
    // The owner is Ann: hers and the room's, never Bo's.
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(ANN), true))),
        ["Ann's pills", "Water the plant"]
    );
    // An unknown face, or the room's line: the room's, nothing of anyone's.
    assert_eq!(
        listed(&mut e, &at, Some(asker(None, false))),
        ["Water the plant"]
    );
    assert_eq!(listed(&mut e, &at, None).len(), 3);
    // Its count of what is set and not yet due is the line's own.
    let page = e
        .answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: true,
                asker: Some(asker(Some(BO), false)),
            },
            &at,
        )
        .unwrap();
    assert_eq!(page["not_yet_due"], 2);
}

/// The memory owner's option 2 (4 Nov, 29e7's "only call your dad"): the
/// room's line is told how many it may not see, a count and nothing of them;
/// a person's line counts none.
#[test]
fn the_rooms_line_is_told_only_how_many_belong_to_someone() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    set_by(&mut e, &at, "Call your mom", Some(ANN));
    set_by(&mut e, &at, "Call your dad", None);
    let page = |e: &mut Engine<Disk>, asker: Asker| {
        e.answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker: Some(asker),
            },
            &at,
        )
        .unwrap()
    };
    let room = page(&mut e, asker(None, false));
    assert_eq!(room["items"].as_array().unwrap().len(), 1);
    assert_eq!(room["hidden"], 1);
    let text = room.to_string();
    assert!(!text.contains("mom") && !text.contains(ANN), "{text}");
    assert_eq!(page(&mut e, asker(Some(ANN), false))["hidden"], 0);
    // No asker, the app's: every item, and no count.
    let all = e
        .answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker: None,
            },
            &at,
        )
        .unwrap();
    assert!(all.get("hidden").is_none());
}

/// The first builder on #4710 (3 Nov 10:09), from lamp-9adf: "remind me to
/// drink water every day at five" set with nobody known in view, then "stop
/// reminding me to drink water" a few seconds later found nothing. A
/// reminder set while nobody known is in view is the room's: anyone in the
/// room hears it listed and stops it by voice; a known person's stays theirs.
#[test]
fn the_room_line_that_set_a_reminder_hears_and_cancels_it_and_never_a_persons() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    let ann = set_by(&mut e, &at, "Ann's pills", Some(ANN));
    let water = set_by(&mut e, &at, "Drink water", None);
    let room = asker(None, false);
    assert_eq!(listed(&mut e, &at, Some(room.clone())), ["Drink water"]);
    let refused = e
        .answer(
            Request::Cancel {
                guard: guard(&e),
                id: ann,
                asker: Some(room.clone()),
            },
            &at,
        )
        .unwrap_err();
    assert_eq!(refused.code, "not_found");
    e.answer(
        Request::Cancel {
            guard: guard(&e),
            id: water,
            asker: Some(room.clone()),
        },
        &at,
    )
    .unwrap();
    assert!(listed(&mut e, &at, Some(room)).is_empty());
    assert_eq!(listed(&mut e, &at, None), ["Ann's pills"]);
}

#[test]
fn a_cancel_or_snooze_by_another_persons_id_is_not_found_and_changes_nothing() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    let ann = set_by(&mut e, &at, "Ann's pills", Some(ANN));
    let room = set_by(&mut e, &at, "Water the plant", None);
    for (id, guest) in [(ann, asker(Some(BO), false)), (ann, asker(None, false))] {
        let refused = e
            .answer(
                Request::Cancel {
                    guard: guard(&e),
                    id,
                    asker: Some(guest.clone()),
                },
                &at,
            )
            .unwrap_err();
        assert_eq!(refused.code, "not_found", "{id} {guest:?}");
    }
    let due_at = now(600_000);
    e.tick(&due_at).unwrap();
    let delivery = get(&mut e, &due_at, ann)["delivery"].as_u64().unwrap();
    let refused = e
        .answer(
            Request::Snooze {
                guard: guard(&e),
                id: ann,
                delivery,
                seconds: 60,
                asker: Some(asker(Some(BO), false)),
            },
            &due_at,
        )
        .unwrap_err();
    assert_eq!(refused.code, "not_found");
    assert_eq!(listed(&mut e, &due_at, None).len(), 2);
    // Ann snoozes her own, and the owner cancels the room's.
    e.answer(
        Request::Snooze {
            guard: guard(&e),
            id: ann,
            delivery,
            seconds: 60,
            asker: Some(asker(Some(ANN), false)),
        },
        &due_at,
    )
    .unwrap();
    e.answer(
        Request::Cancel {
            guard: guard(&e),
            id: room,
            asker: Some(asker(Some(ANN), true)),
        },
        &due_at,
    )
    .unwrap();
    assert_eq!(listed(&mut e, &due_at, None), ["Ann's pills"]);
}

/// The room's timers (option 1 on #4656's after-merge P2), and since the
/// first builder on #4710 (3 Nov 10:09) the room's reminders too: a line with
/// no face seen, at the stove, hears and cancels a timer or reminder set by
/// nobody, short or long. It never hears a person's timer, reminder, or
/// relative reminder.
#[test]
fn the_room_hears_every_one_set_by_nobody_and_never_a_persons() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    let weeks = || When::After {
        seconds: 21 * 86_400,
    };
    let pasta = timer_by(&mut e, &at, "Pasta", None);
    let tea = timer_by(&mut e, &at, "Tea", Some(ANN));
    let pills = set_by(&mut e, &at, "Ann's pills", Some(ANN));
    set_when(&mut e, &at, "Ann's prescription", Some(ANN), weeks());
    set_when(&mut e, &at, "Renew the visa", None, weeks());
    // At the bound and just past it.
    set_when(&mut e, &at, "Roast", None, When::After { seconds: 7_200 });
    set_when(&mut e, &at, "Bread", None, When::After { seconds: 7_201 });
    let room = asker(None, false);
    let nobodys = ["Pasta", "Renew the visa", "Roast", "Bread"];
    assert_eq!(listed(&mut e, &at, Some(room.clone())), nobodys);
    assert_eq!(listed(&mut e, &at, Some(asker(Some(BO), false))), nobodys);
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(ANN), false))),
        [
            "Pasta",
            "Tea",
            "Ann's pills",
            "Ann's prescription",
            "Renew the visa",
            "Roast",
            "Bread"
        ]
    );
    // The owner's line hears every one set by nobody, as every line does.
    assert_eq!(
        listed(&mut e, &at, Some(asker(None, true))),
        ["Pasta", "Renew the visa", "Roast", "Bread"]
    );
    let cancel = |e: &mut Engine<Disk>, id: u64| {
        e.answer(
            Request::Cancel {
                guard: guard(e),
                id,
                asker: Some(room.clone()),
            },
            &at,
        )
    };
    for id in [tea, pills] {
        assert_eq!(cancel(&mut e, id).unwrap_err().code, "not_found", "{id}");
    }
    cancel(&mut e, pasta).unwrap();
    assert_eq!(
        listed(&mut e, &at, Some(room.clone())),
        ["Renew the visa", "Roast", "Bread"]
    );
    // A person's timer keeps its setter: Ann's forget takes it with hers.
    let forgot = e
        .answer(
            Request::Forget {
                guard: guard(&e),
                person: ANN.into(),
            },
            &at,
        )
        .unwrap();
    assert_eq!(forgot["forgotten"], 3);
    assert_eq!(
        listed(&mut e, &at, None),
        ["Renew the visa", "Roast", "Bread"]
    );
}

#[test]
fn a_persons_forget_cancels_every_reminder_they_set_and_survives_a_reopen() {
    let at = now(0);
    let disk = Disk::default();
    let mut e = open(disk.clone(), &at);
    set_by(&mut e, &at, "Ann's pills", Some(ANN));
    set_by(&mut e, &at, "Ann's call", Some(ANN));
    set_by(&mut e, &at, "Bo's call", Some(BO));
    set_by(&mut e, &at, "Water the plant", None);
    let forgot = e
        .answer(
            Request::Forget {
                guard: guard(&e),
                person: ANN.into(),
            },
            &at,
        )
        .unwrap();
    assert_eq!(forgot["forgotten"], 2);
    assert_eq!(listed(&mut e, &at, None), ["Bo's call", "Water the plant"]);
    let refused = e
        .answer(
            Request::Forget {
                guard: guard(&e),
                person: "Ann".into(),
            },
            &at,
        )
        .unwrap_err();
    assert_eq!(refused.code, "bad_request");
    drop(e);
    let mut e = open(disk, &at);
    assert_eq!(listed(&mut e, &at, None), ["Bo's call", "Water the plant"]);
    // Bo hears his own and the room's, never Ann's (gone) or another's.
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(BO), false))),
        ["Bo's call", "Water the plant"]
    );
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(ANN), false))),
        ["Water the plant"]
    );
}

#[test]
fn a_store_from_before_setters_loads_with_every_item_no_persons_and_keeps_the_setter_on_reopen() {
    let at = now(0);
    let disk = Disk::default();
    let mut e = open(disk.clone(), &at);
    // A reminder: a short timer set by nobody is every line's.
    set_by(&mut e, &at, "Call Maria", None);
    set_by(&mut e, &at, "Ann's pills", Some(ANN));
    drop(e);
    // The older build's store: no `person` on the item set without one.
    let stored: Value =
        serde_json::from_slice(disk.0.lock().unwrap().bytes.as_ref().unwrap()).unwrap();
    assert!(stored["items"][0].get("person").is_none());
    assert_eq!(stored["items"][1]["person"], ANN);
    let mut e = open(disk, &at);
    // One with no setter is the room's: every line hears it; Ann's only hers.
    assert_eq!(listed(&mut e, &at, Some(asker(None, true))), ["Call Maria"]);
    assert_eq!(
        listed(&mut e, &at, Some(asker(None, false))),
        ["Call Maria"]
    );
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(BO), false))),
        ["Call Maria"]
    );
    assert_eq!(
        listed(&mut e, &at, Some(asker(Some(ANN), false))),
        ["Call Maria", "Ann's pills"]
    );
    // A setter that is not a person id is refused, never stored.
    let refused = e
        .answer(
            Request::Set {
                wake: false,
                remind: false,
                guard: guard(&e),
                text: "x".into(),
                when: When::After { seconds: 60 },
                person: Some("Ann".into()),
            },
            &at,
        )
        .unwrap_err();
    assert_eq!(refused.code, "bad_request");
}

/// A reminder every so many minutes (the first builder's yes on #4710,
/// 2 Nov 17:4x) is kept, its occurrences come one step apart, and
/// "stop reminding me" (a cancel) ends the whole series.
#[test]
fn every_is_refused_with_its_switch_off_and_cancelled_whole_with_it_on() {
    let hourly = When::Every {
        minutes: None,
        hours: Some(1),
        from: None,
        to: None,
        zone: None,
    };
    let disk = Disk::default();
    let schema = |disk: &Disk| {
        let bytes = disk.0.lock().unwrap().bytes.clone().unwrap();
        serde_json::from_slice::<Value>(&bytes).unwrap()["schema"].clone()
    };
    let mut e = open(disk.clone(), &now(0));
    e.tick(&now(0)).unwrap();
    let refused = e
        .answer(
            Request::Set {
                wake: false,
                remind: false,
                person: None,
                guard: guard(&e),
                text: "Drink some water".into(),
                when: hourly.clone(),
            },
            &now(0),
        )
        .unwrap_err();
    assert_eq!(refused.code, "bad_request");
    // With no `every` kept, the store is one a build from before reads.
    set(&mut e, &now(0), 60);
    assert_eq!(schema(&disk), 1);
    let r = Request::Cancel {
        asker: None,
        guard: guard(&e),
        id: 1,
    };
    e.answer(r, &now(0)).unwrap();
    e.allow_every(true);
    create(&mut e, &now(0), hourly);
    assert_eq!(schema(&disk), 2);
    // This build reads its own schema 2 store back.
    drop(e);
    let mut e = open(disk.clone(), &now(0));
    e.allow_every(true);
    let first = get(&mut e, &now(0), 2)["due_unix_ms"].as_i64().unwrap();
    assert_eq!(first - WALL, 3_600_000);
    // Due, said, acknowledged: the next one is an hour on.
    let mut at = now(1000);
    at.unix_ms = first;
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).oldest.unwrap().id, 2);
    ack(&mut e, &at, 2, 1);
    let second = get(&mut e, &at, 2)["due_unix_ms"].as_i64().unwrap();
    assert_eq!(second - first, 3_600_000);
    // "Stop reminding me": the series is cancelled, nothing more is due.
    e.tick(&at).unwrap();
    let r = Request::Cancel {
        asker: None,
        guard: guard(&e),
        id: 2,
    };
    assert_eq!(e.answer(r, &at).unwrap()["cancelled"], true);
    at.unix_ms = second + 7_200_000;
    at.boot_ms += 10_000;
    e.tick(&at).unwrap();
    assert!(due(&e, &at).oldest.is_none());
}

// 29e7, 2 Nov: reminders said are kept in a said record, one said late
// waits there for an answer, and the same set twice in a moment is one.

const HOUR: u64 = 3_600_000;

fn said(engine: &mut Engine<Disk>, at: &ClockSample, asker: Option<Asker>) -> Vec<Value> {
    engine
        .answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker,
            },
            at,
        )
        .unwrap()["said"]
        .as_array()
        .unwrap()
        .clone()
}
/// Every pending item acknowledged at `at`, oldest first, as the voice says
/// them.
fn ack_all(engine: &mut Engine<Disk>, at: &ClockSample) -> usize {
    engine.tick(at).unwrap();
    let pending: Vec<(u64, u64)> = engine
        .answer(
            Request::List {
                after_id: 0,
                limit: 8,
                pending_only: true,
            },
            at,
        )
        .unwrap()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["id"].as_u64().unwrap(), i["delivery"].as_u64().unwrap()))
        .collect();
    for (id, delivery) in &pending {
        ack(engine, at, *id, *delivery);
    }
    pending.len()
}
fn texts_of(said: &[Value]) -> Vec<&str> {
    said.iter().map(|s| s["text"].as_str().unwrap()).collect()
}

/// The 29e7 sequence: four one-time reminders due while the microphones
/// were closed, said late, then "what reminders did I set earlier?": the
/// list has none set, and all four as said, waiting for an answer. On
/// 29e7 they were 13 to 38 hours late, too late to be said now (#5258):
/// here they are 15 minutes to two hours late.
#[test]
fn four_late_reminders_said_are_kept_as_said_and_wait_for_an_answer() {
    let at = now(0);
    let disk = Disk::default();
    let mut e = open(disk.clone(), &at);
    for (text, seconds) in [
        ("Send the report", 3 * 3_600),
        ("Buy the gift", 4 * 3_600),
        ("Drink water", 4 * 3_600 + 60),
        ("Water timer", 4 * 3_600 + 120),
    ] {
        set_when(&mut e, &at, text, Some(ANN), When::After { seconds });
    }
    let opened = now(5 * HOUR);
    assert_eq!(ack_all(&mut e, &opened), 4);
    let list = e
        .answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker: Some(asker(Some(ANN), false)),
            },
            &opened,
        )
        .unwrap();
    assert_eq!(list["items"], json!([]));
    let said = list["said"].as_array().unwrap();
    // Newest first; all said at the same moment, so the last acked first.
    assert_eq!(
        texts_of(said),
        [
            "Water timer",
            "Drink water",
            "Buy the gift",
            "Send the report"
        ]
    );
    for one in said {
        assert_eq!(one["waiting_for_answer"], true, "{one}");
        assert_eq!(one["on_time"], false);
        assert!(one["late_by_ms"].as_u64().unwrap() > pai_schedule::engine::SAID_LATE_MS);
        assert!(one["said_local"].as_str().is_some() && one["said_day"].as_str().is_some());
    }
    // They survive a restart.
    drop(e);
    let mut e = open(disk, &opened);
    assert_eq!(said_of(&mut e, &opened, ANN).len(), 4);
}
fn said_of(engine: &mut Engine<Disk>, at: &ClockSample, person: &str) -> Vec<Value> {
    said(engine, at, Some(asker(Some(person), false)))
}

#[test]
fn a_line_after_a_late_one_notices_it_and_the_grace_ends_the_wait() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    // Set for three hours, a reminder, not a kitchen timer: said an hour
    // late, not too late (#5258).
    set_when(
        &mut e,
        &at,
        "Stretch",
        Some(ANN),
        When::After { seconds: 3 * 3_600 },
    );
    let late = now(4 * HOUR);
    assert_eq!(ack_all(&mut e, &late), 1);
    assert_eq!(said_of(&mut e, &late, ANN)[0]["waiting_for_answer"], true);
    let revision = e.revision();
    let noticed = e.answer(Request::Noticed {}, &late).unwrap();
    assert_eq!(noticed["noticed"], 1);
    assert_eq!(e.revision(), revision + 1);
    let kept = said_of(&mut e, &late, ANN);
    assert_eq!(kept[0]["waiting_for_answer"], false);
    assert_eq!(kept[0]["text"], "Stretch");
    // Noticing again writes nothing.
    assert_eq!(e.answer(Request::Noticed {}, &late).unwrap()["noticed"], 0);
    assert_eq!(e.revision(), revision + 1);

    // One nobody answers stops waiting after the grace.
    set_when(
        &mut e,
        &late,
        "Pills",
        Some(ANN),
        When::After { seconds: 3 * 3_600 },
    );
    let later = now(8 * HOUR);
    ack_all(&mut e, &later);
    assert_eq!(said_of(&mut e, &later, ANN)[0]["waiting_for_answer"], true);
    let after_grace = now(10 * HOUR + 1);
    assert_eq!(
        said_of(&mut e, &after_grace, ANN)[0]["waiting_for_answer"],
        false
    );
    assert_eq!(
        e.answer(Request::Noticed {}, &after_grace).unwrap()["noticed"],
        0
    );
}

#[test]
fn one_said_on_time_is_kept_as_said_on_time_and_waits_for_nothing() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    timer_by(&mut e, &at, "Tea", None);
    let due = now(600_000);
    assert_eq!(ack_all(&mut e, &due), 1);
    let kept = said(&mut e, &due, None);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["on_time"], true);
    assert_eq!(kept[0]["waiting_for_answer"], false);
    assert_eq!(kept[0]["kind"], "timer");
    // A repeat is not one-time: it goes on, and is not kept as said.
    create(
        &mut e,
        &due,
        When::Daily {
            time: "09:00".into(),
            zone: None,
        },
    );
    ack_all(&mut e, &now(HOUR + 600_000));
    assert_eq!(said(&mut e, &now(HOUR + 600_000), None).len(), 1);
}

#[test]
fn a_line_hears_its_own_and_the_rooms_said_ones_and_a_forget_takes_theirs() {
    let at = now(0);
    let disk = Disk::default();
    let mut e = open(disk.clone(), &at);
    set_when(
        &mut e,
        &at,
        "Ann's pills",
        Some(ANN),
        When::After { seconds: 3 * 3_600 },
    );
    set_when(
        &mut e,
        &at,
        "Bo's call",
        Some(BO),
        When::After { seconds: 3 * 3_600 },
    );
    set_by(&mut e, &at, "Water the plant", None);
    // The room's reminder and timer: every line hears them.
    timer_by(&mut e, &at, "Pasta", None);
    // Each said when it is due: hours late, the room's two would be too
    // late to be said at all (#5258).
    ack_all(&mut e, &now(600_000));
    ack_all(&mut e, &now(4 * HOUR));
    let at = now(4 * HOUR);
    let mut ann = texts_of(&said_of(&mut e, &at, ANN))
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    ann.sort();
    assert_eq!(ann, ["Ann's pills", "Pasta", "Water the plant"]);
    let mut bo = texts_of(&said_of(&mut e, &at, BO))
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    bo.sort();
    assert_eq!(bo, ["Bo's call", "Pasta", "Water the plant"]);
    let mut owner = texts_of(&said(&mut e, &at, Some(asker(None, true))))
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    owner.sort();
    assert_eq!(owner, ["Pasta", "Water the plant"]);
    assert_eq!(said(&mut e, &at, None).len(), 4);
    // An unknown voice hears only the room's.
    let mut room = texts_of(&said(&mut e, &at, Some(asker(None, false))))
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    room.sort();
    assert_eq!(room, ["Pasta", "Water the plant"]);
    e.answer(
        Request::Forget {
            guard: guard(&e),
            person: ANN.into(),
        },
        &at,
    )
    .unwrap();
    let mut ann = texts_of(&said_of(&mut e, &at, ANN))
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    ann.sort();
    assert_eq!(ann, ["Pasta", "Water the plant"]);
    let told = due(&e, &at).told;
    assert_eq!(told.len(), 3);
    assert!(told.iter().all(|d| d.words.person.as_deref() != Some(ANN)));
    assert_eq!(said(&mut e, &at, None).len(), 3);
    drop(e);
    let stored = String::from_utf8(disk.0.lock().unwrap().bytes.clone().unwrap()).unwrap();
    assert!(!stored.contains("Ann's pills"), "{stored}");
}

#[test]
fn the_said_record_keeps_the_last_twenty_and_none_past_a_week() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    for n in 0..25u64 {
        let at = now(n * 60_000);
        set_when(
            &mut e,
            &at,
            &format!("Timer {n}"),
            None,
            When::After { seconds: 1 },
        );
        ack_all(&mut e, &now(n * 60_000 + 1_000));
    }
    let at = now(30 * 60_000);
    let kept = said(&mut e, &at, None);
    assert_eq!(kept.len(), pai_schedule::engine::SAID_KEPT);
    assert_eq!(kept[0]["text"], "Timer 24");
    assert_eq!(kept[19]["text"], "Timer 5");
    let deeds = due(&e, &at).told;
    assert_eq!(deeds.len(), pai_msgs::ScheduleNext::MOST);
    assert_eq!(deeds.first().unwrap().words.text, "Timer 9");
    assert_eq!(deeds.last().unwrap().words.text, "Timer 24");
    // A plain list, the app's, is as it was: no said record.
    let plain = e
        .answer(
            Request::List {
                after_id: 0,
                limit: 8,
                pending_only: false,
            },
            &at,
        )
        .unwrap();
    assert!(plain.get("said").is_none(), "{plain}");
    // Nor a later page.
    let later = e
        .answer(
            Request::ListSet {
                after_id: 1,
                limit: 8,
                pending_only: false,
                asker: None,
            },
            &at,
        )
        .unwrap();
    assert!(later.get("said").is_none(), "{later}");
    let week = now(8 * 24 * HOUR);
    assert!(said(&mut e, &week, None).is_empty());
}

#[test]
fn a_store_without_a_said_record_or_with_one_entry_unread_loads() {
    let at = now(0);
    let disk = Disk::default();
    let mut e = open(disk.clone(), &at);
    timer_by(&mut e, &at, "Tea", None);
    drop(e);
    let mut stored: Value =
        serde_json::from_slice(disk.0.lock().unwrap().bytes.as_ref().unwrap()).unwrap();
    assert!(stored.get("said").is_none(), "{stored}");
    let mut e = open(disk.clone(), &at);
    ack_all(&mut e, &now(600_000));
    drop(e);
    stored = serde_json::from_slice(disk.0.lock().unwrap().bytes.as_ref().unwrap()).unwrap();
    assert_eq!(stored["said"].as_array().unwrap().len(), 1);
    // A newer build's entry this build can't read is dropped, not the store.
    stored["told"]
        .as_array_mut()
        .unwrap()
        .push(json!({"future":true}));
    stored["said"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":1,"text":7}));
    disk.0.lock().unwrap().bytes = Some(serde_json::to_vec(&stored).unwrap());
    let mut e = open(disk, &now(600_000));
    assert_eq!(said(&mut e, &now(600_000), None).len(), 1);
    assert_eq!(due(&e, &now(600_000)).told.len(), 1);
}

/// The engine sets what it is asked to, twice if asked twice: the same
/// timer asked for again in a moment is the voice's adapter's to catch
/// (29e7's ids 8 and 9), by each item's `set_unix_ms`.
#[test]
fn list_set_says_when_each_was_set_to_the_millisecond() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    timer_by(&mut e, &at, "Drink water", Some(ANN));
    timer_by(&mut e, &now(29_000), "Drink water", Some(ANN));
    let page = e
        .answer(
            Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker: Some(asker(Some(ANN), false)),
            },
            &now(30_000),
        )
        .unwrap();
    let set: Vec<_> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["set_unix_ms"].as_i64().unwrap())
        .collect();
    assert_eq!(set, [WALL, WALL + 29_000]);
}

/// However late one is, it stays due until it was said. On lamp-e82d a one-minute timer came back 18.4 hours later as "your
/// timer is done" (#5258); a reminder for 23:58 was never heard of when the lamp was back at 00:01. Whether a late one still
/// means anything is told by who says it, who knows how late it is.
#[test]
fn however_late_one_is_it_stays_due_until_it_was_said() {
    let disk = Disk::default();
    let mut e = Engine::open(disk.clone(), "Asia/Ho_Chi_Minh", &now(0), STORE).unwrap();
    set(&mut e, &now(0), 60);
    let when = When::At {
        time: "23:58".into(),
        day: None,
        zone: None,
        fold: None,
    };
    let tablet = set_when(&mut e, &now(0), "Take the tablet", None, when);
    // 18.4 hours on, first in the same run and then after a power cut.
    let woke = now(60_000 + 66_240_000);
    e.tick(&woke).unwrap();
    assert_eq!(due(&e, &woke).pending, 2);
    drop(e);
    let mut back = woke;
    back.boot_id = "boot-b".into();
    back.boot_ms = 5_000;
    let mut e = open(disk.clone(), &back);
    e.tick(&back).unwrap();
    let oldest = due(&e, &back).oldest.unwrap();
    assert_eq!((oldest.id, oldest.late_by_ms), (1, Some(66_240_000)));
    ack(&mut e, &back, 1, 1);
    assert_eq!(due_of(&e, &back), Some(tablet));
    ack(&mut e, &back, tablet, 1);
    assert_eq!(e.counts(&back), (0, 0, 0));
    assert_eq!(said(&mut e, &back, None).len(), 2);
}

/// A daily one missed for days is due once, late by its newest, and goes on with the next.
#[test]
fn a_repeat_missed_for_days_is_due_once_and_goes_on() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let daily = When::Daily {
        time: "09:00".into(),
        zone: None,
    };
    create(&mut e, &now(0), daily);
    let first = get(&mut e, &now(0), 1)["due_unix_ms"].as_i64().unwrap();
    drop(e);
    let mut at = now(0);
    at.boot_id = "boot-b".into();
    at.boot_ms = 1_000;
    at.unix_ms = first + 2 * 86_400_000 + 3 * HOUR as i64;
    let mut e = open(disk.clone(), &at);
    e.tick(&at).unwrap();
    let late = due(&e, &at).oldest.unwrap();
    assert_eq!(late.late_by_ms, Some(3 * HOUR));
    ack(&mut e, &at, 1, late.delivery);
    let item = get(&mut e, &at, 1);
    assert_eq!(item["state"], "scheduled");
    assert_eq!(item["due_unix_ms"].as_i64(), Some(first + 3 * 86_400_000));
}

/// A store with some that an older build dropped is read, and a person's `forget` reaches those too.
#[test]
fn those_an_older_build_dropped_are_read_and_forgotten() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set_by(&mut e, &now(0), "Water the plant", Some(ANN));
    e.tick(&now(HOUR)).unwrap();
    ack(&mut e, &now(HOUR), 1, 1);
    drop(e);
    let mut stored: Value =
        serde_json::from_slice(disk.0.lock().unwrap().bytes.as_ref().unwrap()).unwrap();
    stored["dropped_late"] = stored["said"].take();
    stored.as_object_mut().unwrap().remove("said");
    stored["last_receipt"] = Value::Null;
    disk.0.lock().unwrap().bytes = Some(serde_json::to_vec(&stored).unwrap());
    let kept = |disk: &Disk| {
        let bytes = disk.0.lock().unwrap().bytes.clone().unwrap();
        String::from_utf8(bytes)
            .unwrap()
            .contains("Water the plant")
    };
    let mut e = open(disk.clone(), &now(HOUR));
    assert!(
        said(&mut e, &now(HOUR), None).is_empty(),
        "never told as said"
    );
    assert!(kept(&disk));
    let request = Request::Forget {
        guard: guard(&e),
        person: ANN.into(),
    };
    assert_eq!(e.answer(request, &now(HOUR)).unwrap()["ok"], true);
    assert!(!kept(&disk));
}

fn due_of(engine: &Engine<Disk>, at: &ClockSample) -> Option<u64> {
    due(engine, at).oldest.map(|oldest| oldest.id)
}

// C68, lamp-06c1 on 11 Nov at 01:30: "Call the plumber." was said, "snooze
// it" came 9 s later, and the reminder, gone from the set list once said,
// could not be snoozed. One just said may be snoozed or cancelled for
// `SAID_SNOOZABLE_MS` after it, across a restart; never after.

fn snooze_said(
    engine: &mut Engine<Disk>,
    at: &ClockSample,
    id: u64,
    delivery: u64,
    asker: Option<Asker>,
) -> Result<Value, pai_schedule::engine::Error> {
    engine.answer(
        Request::Snooze {
            guard: guard(engine),
            id,
            delivery,
            seconds: 300,
            asker,
        },
        at,
    )
}

#[test]
fn a_one_time_reminder_just_said_is_snoozed_again_within_its_window_across_a_restart() {
    use pai_schedule::engine::SAID_SNOOZABLE_MS;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let id = set(&mut e, &now(0), 60)["id"].as_u64().unwrap();
    assert_eq!(ack_all(&mut e, &now(61_000)), 1);
    let listed = said(&mut e, &now(70_000), None);
    assert_eq!(listed[0]["can_snooze_or_cancel"], true, "{listed:?}");
    assert_eq!(listed[0]["delivery"], 1);
    assert_eq!(
        listed[0]["until_unix_ms"],
        listed[0]["said_unix_ms"].as_i64().unwrap() + SAID_SNOOZABLE_MS
    );
    // The service restarts 9 s after it was said: still snoozable.
    let mut e = open(disk.clone(), &now(70_000));
    let snoozed = snooze_said(&mut e, &now(70_000), id, 1, None).unwrap();
    assert_eq!(snoozed["snoozed"], true, "{snoozed}");
    assert_eq!(snoozed["delivery"], 2);
    assert_eq!(snoozed["due_unix_ms"], WALL + 370_000);
    assert_eq!(get(&mut e, &now(70_000), id)["snoozed"], true);
    // Once: the said record no longer offers it.
    assert!(said(&mut e, &now(71_000), None)[0]["can_snooze_or_cancel"].is_null());
    // Due again five minutes on, and said once more.
    e.tick(&now(370_000)).unwrap();
    assert_eq!(due_of(&e, &now(370_000)), Some(id));
    // A second store opens what this one wrote, receipt and all.
    open(disk, &now(371_000));
}

#[test]
fn a_later_announcement_and_restart_keep_the_first_timer_until_the_minds_let_it_go() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let id = set(&mut e, &now(0), 60)["id"].as_u64().unwrap();
    set(&mut e, &now(0), 240);
    assert_eq!(ack_all(&mut e, &now(61_000)), 1);
    assert_eq!(ack_all(&mut e, &now(241_000)), 1);
    let at = now(61_000 + 599_999);
    let mut e = open(disk, &at);
    let snoozed = snooze_said(&mut e, &at, id, 1, None).unwrap();
    assert_eq!(snoozed["due_unix_ms"], at.unix_ms + 300_000);
    assert!(snooze_said(&mut e, &at, id, 1, None).is_err());
}

#[test]
fn a_one_time_reminder_said_longer_ago_than_its_window_is_never_snoozed_or_cancelled() {
    use pai_schedule::engine::SAID_SNOOZABLE_MS;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let id = set(&mut e, &now(0), 60)["id"].as_u64().unwrap();
    ack_all(&mut e, &now(61_000));
    let past = now(61_000 + SAID_SNOOZABLE_MS as u64 + 1);
    let refused = snooze_said(&mut e, &past, id, 1, None).unwrap_err();
    assert_eq!(refused.code, "not_found");
    let refused = e
        .answer(
            Request::Cancel {
                guard: guard(&e),
                id,
                asker: None,
            },
            &past,
        )
        .unwrap_err();
    assert_eq!(refused.code, "not_found");
    assert!(said(&mut e, &past, None)[0]["can_snooze_or_cancel"].is_null());
    open(disk, &past);
}

#[test]
fn a_one_time_reminder_just_said_is_cancelled_for_good_and_only_by_its_own_line() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    e.tick(&now(0)).unwrap();
    let id = e
        .answer(
            Request::Set {
                wake: false,
                remind: false,
                person: Some(ANN.into()),
                guard: guard(&e),
                text: "Call the plumber".into(),
                when: When::After { seconds: 60 },
            },
            &now(0),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    ack_all(&mut e, &now(61_000));
    // Bo's line, and the room's, neither hear nor change Ann's.
    for other in [asker(Some(BO), false), asker(None, false)] {
        assert!(said(&mut e, &now(65_000), Some(other.clone())).is_empty());
        let refused = snooze_said(&mut e, &now(65_000), id, 1, Some(other.clone())).unwrap_err();
        assert_eq!(refused.code, "not_found");
        let refused = e
            .answer(
                Request::Cancel {
                    guard: guard(&e),
                    id,
                    asker: Some(other),
                },
                &now(65_000),
            )
            .unwrap_err();
        assert_eq!(refused.code, "not_found");
    }
    let ann = Some(asker(Some(ANN), false));
    let cancelled = e
        .answer(
            Request::Cancel {
                guard: guard(&e),
                id,
                asker: ann.clone(),
            },
            &now(66_000),
        )
        .unwrap();
    assert_eq!(cancelled["cancelled"], true, "{cancelled}");
    assert_eq!(cancelled["delivery"], 1);
    // Ended for good: not snoozed after, never due again.
    let refused = snooze_said(&mut e, &now(67_000), id, 1, ann).unwrap_err();
    assert_eq!(refused.code, "not_found");
    e.tick(&now(400_000)).unwrap();
    assert_eq!(due_of(&e, &now(400_000)), None);
    open(disk, &now(400_000));
}

/// `schedule/next` (contract 0.189): what is still to come, the soonest first, each with whose it
/// is. One that is due is no longer in it, and past what a list holds only how many more there are.
#[test]
fn what_is_still_to_come_is_said_soonest_first_with_whose_it_is() {
    let mut e = open(Disk::default(), &now(0));
    assert_eq!(e.next(), pai_msgs::ScheduleNext::default());
    let ana = "p-0123456789abcdef";
    let mut one = |seconds: u64, person: Option<&str>| {
        let request = Request::Set {
            wake: false,
            remind: false,
            person: person.map(str::to_owned),
            guard: guard(&e),
            text: format!("in {seconds}"),
            when: When::After { seconds },
        };
        e.answer(request, &now(0)).unwrap();
    };
    one(600, Some(ana));
    one(60, None);
    let ahead = e.next();
    ahead.check().unwrap();
    let said: Vec<_> = (ahead.items.iter())
        .map(|item| {
            (
                item.text.as_str(),
                item.person.as_deref(),
                item.due_unix_ms - WALL,
            )
        })
        .collect();
    assert_eq!(
        said,
        [("in 60", None, 60_000), ("in 600", Some(ana), 600_000)]
    );
    assert_eq!(ahead.items[0].due_local, "2026-10-14T08:01");
    assert!(!ahead.items[0].again);
    e.tick(&now(60_001)).unwrap();
    assert_eq!(e.next().items.len(), 1);
    for n in 0..MAX_ITEMS.min(20) as u64 {
        set(&mut e, &now(60_001), 700 + n);
    }
    let full = e.next();
    full.check().unwrap();
    assert_eq!((full.items.len(), full.more), (16, 5));
}

/// An agent sets and hears for the person it works for, and changes only what its own work set (contract
/// 0.207): not that person's own, nor another work's, which it is told. The store keeps whose it is.
#[test]
fn an_agents_work_changes_only_what_it_set_itself() {
    use pai_schedule::tools::Ask;
    let at = now(0);
    let disk = Disk::default();
    let engine = std::cell::RefCell::new(open(disk.clone(), &at));
    let person = "p-0123456789abcdef";
    let ask = |work: Option<u64>, name: &str, args: Value, at: &ClockSample| {
        let source = work.map(pai_msgs::ActRequest::agents);
        let line = json!({"op": "call", "name": name, "args": args, "id": "a-1", "claim": {"source": source},
            "caller": {"asker": {"person": person}, "setter": person}});
        Ask::of(&line).unwrap().answer(&|request: &Request| {
            let said = engine.borrow_mut().answer(request.clone(), at);
            said.unwrap_or_else(|error| pai_schedule::protocol::refusal(error.code, error.message))
        })
    };
    let set = |work, text: &str, seconds: u64| {
        let set = ask(
            work,
            "set_timer",
            json!({"text": text, "seconds": seconds}),
            &at,
        );
        set["result"]["id"]
            .as_u64()
            .unwrap_or_else(|| panic!("{set}"))
    };
    let own = set(None, "the person's", 600);
    let sevens = set(Some(7), "work seven's", 60);
    let other = set(Some(70), "work seventy's", 600);

    let listed = ask(Some(7), "list_reminders", json!({}), &at);
    let yours: Vec<_> = (listed["result"]["items"].as_array().unwrap().iter())
        .map(|item| {
            (
                item["id"].as_u64().unwrap(),
                item["yours"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(yours, [(own, false), (sevens, true), (other, false)]);
    let persons = ask(None, "list_reminders", json!({}), &at);
    assert!(persons["result"]["items"][0].get("yours").is_none());

    for id in [own, other] {
        for (name, args) in [
            ("cancel_reminder", json!({"id": id})),
            (
                "cancel_reminder",
                json!({"text": if id == own { "person's" } else { "seventy's" }}),
            ),
            ("snooze_reminder", json!({"id": id, "seconds": 60})),
            ("move_reminder", json!({"id": id, "time": "10:00"})),
        ] {
            let said = ask(Some(7), name, args, &at);
            assert_eq!(
                (&said["ok"], &said["code"]),
                (&json!(false), &json!("not_yours")),
                "{name} {id}"
            );
        }
    }
    assert_eq!(
        ask(Some(7), "cancel_reminder", json!({"id": 99}), &at)["code"],
        "not_found"
    );

    // Kept over a restart, and in one just said, which may still be snoozed.
    *engine.borrow_mut() = open(disk.clone(), &at);
    let later = now(61_000);
    engine.borrow_mut().tick(&later).unwrap();
    ack(&mut engine.borrow_mut(), &later, sevens, 1);
    let snooze = |work| {
        ask(
            Some(work),
            "snooze_reminder",
            json!({"id": sevens, "seconds": 300}),
            &later,
        )
    };
    assert_eq!(snooze(70)["code"], "not_yours");
    assert_eq!(snooze(7)["result"]["snoozed"], true);
    assert_eq!(
        ask(Some(7), "cancel_reminder", json!({"id": sevens}), &later)["ok"],
        true
    );
    // The person changes any of theirs, whoever set it for them.
    assert_eq!(
        ask(None, "cancel_reminder", json!({"id": other}), &later)["ok"],
        true
    );
}

fn schedule_skill(engine: &mut Engine<Disk>, at: &ClockSample, when: When) -> u64 {
    engine
        .answer(
            Request::SetSkill {
                guard: guard(engine),
                text: "Read my agenda".into(),
                skill: "agenda".into(),
                cause: "line-42".into(),
                person: Some("p-0123456789abcdef".into()),
                when,
            },
            at,
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap()
}

#[test]
fn scheduled_skill_text_has_the_same_limit_and_reason_as_a_reminder() {
    let mut engine = open(Disk::default(), &now(0));
    let request = |engine: &Engine<Disk>, text: String| Request::SetSkill {
        guard: guard(engine),
        text,
        skill: "agenda".into(),
        cause: "line-42".into(),
        person: None,
        when: When::After { seconds: 60 },
    };
    let full = "茶".repeat(100);
    let before = engine.revision();
    for (text, reason) in [
        (format!("{full}!"), "300 UTF-8 bytes"),
        ("a\nb".into(), "control character"),
    ] {
        let error = engine.answer(request(&engine, text), &now(0)).unwrap_err();
        assert_eq!(error.code, "bad_text");
        assert!(error.message.contains(reason));
        assert_eq!(engine.revision(), before);
    }
    let saved = engine.answer(request(&engine, full), &now(0)).unwrap();
    assert_eq!(saved["id"], 1);
}

#[test]
fn scheduled_skill_and_timer_due_together_are_collected_independently() {
    let disk = Disk::default();
    let mut engine = open(disk.clone(), &now(0));
    let id = schedule_skill(&mut engine, &now(0), When::After { seconds: 1 });
    let timer = set(&mut engine, &now(0), 1)["id"].as_u64().unwrap();
    let at = now(1_000);
    let mut engine = open(disk, &at);
    engine.tick(&at).unwrap();
    let both = due(&engine, &at);
    both.check().unwrap();
    assert_eq!(both.pending, 1);
    assert_eq!(both.oldest.as_ref().unwrap().id, timer);
    assert_eq!(both.skill.as_ref().unwrap().id, id);
    let wire = serde_json::to_string(&both).unwrap();
    for private in ["agenda", "Read my", "line-42", "p-0123"] {
        assert!(!wire.contains(private));
    }
    let list = engine
        .answer(
            Request::List {
                after_id: 0,
                limit: 8,
                pending_only: true,
            },
            &at,
        )
        .unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["items"][0]["id"], timer);
    assert!(engine.answer(Request::Get { id }, &at).is_err());
    assert!(
        engine
            .answer(
                Request::Ack {
                    guard: guard(&engine),
                    id,
                    delivery: 1
                },
                &at
            )
            .is_err()
    );
    assert!(
        engine
            .answer(
                Request::AckSkill {
                    guard: guard(&engine),
                    id: timer,
                    delivery: 1
                },
                &at
            )
            .is_err()
    );
    let get = |store: &str, id, delivery| Request::GetSkill {
        store_id: store.into(),
        id,
        delivery,
    };
    for wrong in [
        get("another", id, 1),
        get(STORE, timer, 1),
        get(STORE, id, 2),
    ] {
        assert!(engine.answer(wrong, &at).is_err());
    }
    ack(&mut engine, &at, timer, 1);
    assert_eq!(due(&engine, &at).pending, 0);
    assert!(due(&engine, &at).skill.is_some());
    let work = engine.answer(get(STORE, id, 1), &at).unwrap();
    assert_eq!(
        work["work"],
        json!({"skill":"agenda","cause":"line-42","words":"Read my agenda",
            "because":"A person scheduled this run for Wednesday 2026-10-14 at 08:00:01 (Etc/UTC)."})
    );
    assert_eq!(work["person"], "p-0123456789abcdef");
    engine
        .answer(
            Request::AckSkill {
                guard: guard(&engine),
                id,
                delivery: 1,
            },
            &at,
        )
        .unwrap();
    assert!(due(&engine, &at).skill.is_none());
    assert!(engine.answer(get(STORE, id, 1), &at).is_err());
}

#[test]
fn scheduled_skill_explains_the_due_day_after_a_late_restart() {
    let disk = Disk::default();
    let mut engine = open(disk.clone(), &now(0));
    let id = schedule_skill(
        &mut engine,
        &now(0),
        When::Daily {
            time: "08:30".into(),
            zone: Some("Asia/Ho_Chi_Minh".into()),
        },
    );
    drop(engine);
    // Friday 07:00 UTC is Friday 14:00 in the scheduled zone.
    let late = now(47 * 3_600_000);
    let mut engine = open(disk, &late);
    engine.tick(&late).unwrap();
    let get = Request::GetSkill {
        store_id: STORE.into(),
        id,
        delivery: 1,
    };
    let reply = engine.answer(get.clone(), &late).unwrap();
    let why = &reply["work"]["because"];
    assert_eq!(
        why,
        "A person scheduled this run for Friday 2026-10-16 at 08:30:00 (Asia/Ho_Chi_Minh)."
    );
    assert_eq!(engine.answer(get, &late).unwrap()["work"]["because"], *why);
}

#[test]
fn scheduled_skill_without_a_known_clock_never_reports_a_guessed_day() {
    let at = |ms| ClockSample {
        wall_trusted: false,
        ..now(ms)
    };
    let mut engine = open(Disk::default(), &at(0));
    let id = schedule_skill(&mut engine, &at(0), When::After { seconds: 1 });
    let get = Request::GetSkill {
        store_id: STORE.into(),
        id,
        delivery: 1,
    };
    let reply = engine.answer(get, &at(1000)).unwrap();
    assert_eq!(reply["work"]["because"], "A person scheduled this run.");
}

#[test]
fn scheduled_skill_weekdays_skips_the_weekend_and_keeps_the_ask_until_forgotten() {
    let disk = Disk::default();
    // WALL is Wednesday at 08:00 UTC. Start on Friday.
    let day = 86_400_000;
    let friday = now(2 * day);
    let mut engine = open(disk.clone(), &friday);
    let id = schedule_skill(
        &mut engine,
        &friday,
        When::Weekdays {
            time: "08:30".into(),
            zone: None,
        },
    );
    let next = engine.next();
    assert_eq!(next.items[0].kind, pai_msgs::ScheduledKind::Skill);
    assert_eq!(next.items[0].text, "agenda");
    assert!(next.items[0].again);
    let at = now(2 * day + 1_800_000);
    engine.tick(&at).unwrap();
    assert_eq!(due(&engine, &at).skill.unwrap().delivery, 1);
    engine
        .answer(
            Request::AckSkill {
                guard: guard(&engine),
                id,
                delivery: 1,
            },
            &at,
        )
        .unwrap();
    let mut engine = open(disk, &at);
    for d in [3, 4, 5] {
        let at = now(d * day + 1_800_000);
        engine.tick(&at).unwrap();
        assert_eq!(
            due(&engine, &at).skill.map(|w| w.delivery),
            (d == 5).then_some(2)
        );
    }
    let at = now(5 * day + 1_800_000);
    assert!(
        engine
            .answer(
                Request::AckSkill {
                    guard: guard(&engine),
                    id,
                    delivery: 1
                },
                &at
            )
            .is_err()
    );
    engine
        .answer(
            Request::Forget {
                guard: guard(&engine),
                person: "p-0123456789abcdef".into(),
            },
            &at,
        )
        .unwrap();
    assert!(due(&engine, &at).skill.is_none());
    assert_eq!(engine.counts(&at).0, 0);
}

#[test]
fn scheduled_skill_morning_repeat_can_be_stopped_by_the_person_who_asked() {
    let mut engine = open(Disk::default(), &now(0));
    let id = schedule_skill(
        &mut engine,
        &now(0),
        When::Daily {
            time: "08:30".into(),
            zone: None,
        },
    );
    let upcoming = engine.next();
    assert_eq!(upcoming.items.len(), 1);
    assert!(upcoming.items[0].again);
    assert_eq!(upcoming.items[0].id, id);
    let cancel = Request::Cancel {
        guard: guard(&engine),
        asker: Some(asker(Some(ANN), false)),
        id,
    };
    engine.answer(cancel, &now(1)).unwrap();
    assert!(engine.next().items.is_empty());
    let tomorrow = now(86_400_000 + 1_800_000);
    engine.tick(&tomorrow).unwrap();
    assert!(due(&engine, &tomorrow).skill.is_none());
}

#[test]
fn scheduled_skill_blocked_survives_restart_without_holding_up_the_next_one() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let first = schedule_skill(&mut e, &now(0), When::After { seconds: 1 });
    let second = schedule_skill(&mut e, &now(0), When::After { seconds: 2 });
    let at = now(2000);
    e.tick(&at).unwrap();
    let store_id = e.store_id().to_owned();
    let refused = Request::SkillBlocked {
        store_id: store_id.clone(),
        id: first,
        delivery: 1,
        why: "no_harness".into(),
    };
    let read = Request::SkillNews {
        store_id: store_id.clone(),
        after_id: 0,
    };
    e.answer(refused.clone(), &at).unwrap();
    let mut e = open(disk.clone(), &at);
    let get = Request::GetSkill {
        store_id: store_id.clone(),
        id: first,
        delivery: 1,
    };
    let work = e.answer(get, &at).unwrap();
    assert_eq!(work["next"], serde_json::json!([second, 1]));
    assert_eq!(work["blocked"], "no_harness");
    e.answer(
        Request::AckSkill {
            guard: guard(&e),
            id: second,
            delivery: 1,
        },
        &at,
    )
    .unwrap();
    assert_eq!(
        e.answer(read.clone(), &at).unwrap()["news"]["why"],
        "no_harness"
    );
    let told = Request::SkillTold {
        store_id,
        id: first,
        delivery: 1,
    };
    e.answer(told, &at).unwrap();
    let mut e = open(disk, &at);
    assert_eq!(e.answer(refused, &at).unwrap()["changed"], false);
    assert!(e.answer(read, &at).unwrap()["news"].is_null());
    assert_eq!(due(&e, &at).skill.unwrap().id, first);
}

#[test]
fn scheduled_skill_timeout_at_seven_then_off_at_seven_oh_one_is_told_once() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let id = schedule_skill(
        &mut e,
        &now(0),
        When::Daily {
            time: "07:00".into(),
            zone: None,
        },
    );
    let seven = 23 * 3_600_000;
    let store_id = e.store_id().to_owned();
    let refusal = |why: &str| Request::SkillBlocked {
        store_id: store_id.clone(),
        id,
        delivery: 1,
        why: why.into(),
    };
    let news = Request::SkillNews {
        store_id: store_id.clone(),
        after_id: 0,
    };
    let at = now(seven);
    e.tick(&at).unwrap();
    e.answer(refusal("timeout"), &at).unwrap();
    assert_eq!(
        e.answer(news.clone(), &at).unwrap()["news"]["why"],
        "timeout"
    );
    let later = now(seven + 60_000);
    e.answer(refusal("skill_off"), &later).unwrap();
    let mut e = open(disk, &later);
    assert_eq!(
        e.answer(news.clone(), &later).unwrap()["news"]["why"],
        "skill_off"
    );
    let revision = e.revision();
    e.answer(refusal("skill_off"), &later).unwrap();
    assert_eq!(e.revision(), revision);
    e.answer(
        Request::SkillTold {
            store_id: store_id.clone(),
            id,
            delivery: 1,
        },
        &later,
    )
    .unwrap();
    e.answer(refusal("timeout"), &later).unwrap();
    assert!(e.answer(news, &later).unwrap()["news"].is_null());
    assert_eq!(due(&e, &later).skill.unwrap().id, id);
}

#[test]
fn a_late_list_keeps_the_last_known_time_but_cannot_start_the_skill() {
    use std::collections::BTreeMap;
    let disk = Disk::default();
    let pages = BTreeMap::from([(
        "agenda".to_owned(),
        pai_msgs::SkillTime::Weekdays {
            time: "08:30".into(),
        },
    )]);
    let mut e = open(disk.clone(), &now(0));
    e.installed(Some(&pages), &now(0)).unwrap();
    let set = e.next();
    let id = set.items[0].id;
    let mut e = open(disk, &now(100));
    assert!(e.next().items.is_empty());
    e.installed(Some(&pages), &now(100)).unwrap();
    for ms in [200, 300, 400] {
        e.installed(None, &now(ms)).unwrap();
        assert_eq!(e.next(), set);
    }
    e.installed(Some(&BTreeMap::new()), &now(500)).unwrap();
    assert!(e.next().items.is_empty());
    e.installed(Some(&pages), &now(600)).unwrap();
    let new = e.next().items[0].id;
    assert_ne!(id, new);
    e.installed(None, &now(700)).unwrap();
    let at = now(1_800_000);
    e.tick(&at).unwrap();
    assert!(e.next().items.is_empty());
    assert!(due(&e, &at).skill.is_none());
    e.installed(Some(&pages), &at).unwrap();
    assert_eq!(due(&e, &at).skill.unwrap().id, new);
}

#[test]
fn installed_page_is_due_once_and_only_while_still_listed() {
    use std::collections::BTreeMap;
    let disk = Disk::default();
    let pages = BTreeMap::from([(
        "agenda".to_owned(),
        pai_msgs::SkillTime::Weekdays {
            time: "08:30".into(),
        },
    )]);
    let mut e = open(disk.clone(), &now(0));
    let spoken = schedule_skill(&mut e, &now(0), When::After { seconds: 7200 });
    e.installed(Some(&pages), &now(0)).unwrap();
    let id = e.next().items[0].id;
    assert_ne!(spoken, id);
    let rev = e.revision();
    e.installed(Some(&pages), &now(500)).unwrap();
    assert_eq!(e.revision(), rev);
    let at = now(1_800_000);
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).skill.unwrap().id, id);
    let get = Request::GetSkill {
        store_id: e.store_id().into(),
        id,
        delivery: 1,
    };
    let mut e = open(disk.clone(), &at);
    assert!(due(&e, &at).skill.is_none());
    assert!(e.answer(get.clone(), &at).is_err());
    e.installed(Some(&pages), &at).unwrap();
    let item = e.answer(get.clone(), &at).unwrap();
    assert_eq!(
        item["work"]["because"],
        "The skill scheduled this run for Wednesday 2026-10-14 at 08:30:00 (Etc/UTC)."
    );
    assert_eq!(item["work"]["skill"], "agenda");
    assert!(item["person"].is_null());
    e.installed(None, &at).unwrap();
    assert!(e.answer(get.clone(), &at).is_err());
    e.installed(Some(&pages), &at).unwrap();
    e.answer(
        Request::AckSkill {
            guard: guard(&e),
            id,
            delivery: 1,
        },
        &at,
    )
    .unwrap();
    let mut e = open(disk, &at);
    e.installed(Some(&pages), &at).unwrap();
    assert!(e.answer(get, &at).is_err());
    assert!(due(&e, &at).skill.is_none());
    assert_eq!(e.next().items.len(), 2);
    e.installed(Some(&BTreeMap::new()), &at).unwrap();
    assert_eq!(e.next().items.len(), 1);
    assert_eq!(e.next().items[0].id, spoken);
}

#[test]
fn installed_page_retimed_or_removed_withdraws_the_old_start() {
    use std::collections::BTreeMap;
    let mut e = open(Disk::default(), &now(0));
    let pages = |time: &str| {
        BTreeMap::from([(
            "agenda".to_owned(),
            pai_msgs::SkillTime::Daily { time: time.into() },
        )])
    };
    let at = now(1_800_000);
    e.installed(Some(&pages("08:30")), &now(0)).unwrap();
    e.tick(&at).unwrap();
    let id = due(&e, &at).skill.unwrap().id;
    e.installed(Some(&pages("09:00")), &at).unwrap();
    assert!(due(&e, &at).skill.is_none());
    assert_ne!(e.next().items[0].id, id);
    let later = now(3_600_000);
    e.tick(&later).unwrap();
    assert!(due(&e, &later).skill.is_some());
    e.installed(Some(&BTreeMap::new()), &later).unwrap();
    assert!(due(&e, &later).skill.is_none());
}

#[test]
fn installed_page_missed_while_off_is_owed_by_name_and_tomorrow_can_still_run() {
    use std::collections::BTreeMap;
    let disk = Disk::default();
    let pages = BTreeMap::from([(
        "agenda".to_owned(),
        pai_msgs::SkillTime::Daily {
            time: "08:30".into(),
        },
    )]);
    let mut e = open(disk.clone(), &now(0));
    e.installed(Some(&pages), &now(0)).unwrap();
    let id = e.next().items[0].id;
    let store_id = e.store_id().to_owned();
    let late = now(3_600_000);
    let read = Request::SkillNews {
        store_id: store_id.clone(),
        after_id: 0,
    };
    for _ in 0..2 {
        e = open(disk.clone(), &late);
        e.tick(&late).unwrap();
        e.installed(Some(&pages), &late).unwrap();
        let notice = due(&e, &late);
        notice.check().unwrap();
        assert!(notice.skill.is_none() && notice.missed_skill);
        assert!(
            e.answer(
                Request::GetSkill {
                    store_id: store_id.clone(),
                    id,
                    delivery: 1
                },
                &late
            )
            .is_err()
        );
        let news = e.answer(read.clone(), &late).unwrap();
        assert_eq!(news["news"]["missed"], true);
        assert_eq!(news["news"]["skill"], "agenda");
        assert_eq!(news["news"]["late_by_ms"], 1_800_000);
        assert!(!serde_json::to_string(&notice).unwrap().contains("agenda"));
        assert_eq!(e.next().items[0].id, id);
    }
    let tomorrow = now(86_400_000 + 1_800_000);
    e.tick(&tomorrow).unwrap();
    assert_eq!(due(&e, &tomorrow).skill.unwrap().delivery, 2);
    e.answer(
        Request::AckSkill {
            guard: guard(&e),
            id,
            delivery: 2,
        },
        &tomorrow,
    )
    .unwrap();
    e.answer(
        Request::SkillTold {
            store_id,
            id,
            delivery: 1,
        },
        &tomorrow,
    )
    .unwrap();
    e = open(disk, &tomorrow);
    e.installed(Some(&pages), &tomorrow).unwrap();
    assert!(!due(&e, &tomorrow).missed_skill);
    assert!(e.answer(read, &tomorrow).unwrap()["news"].is_null());
}

#[test]
fn installed_page_restarting_exactly_on_the_next_run_misses_only_yesterday() {
    let disk = Disk::default();
    let pages = std::collections::BTreeMap::from([(
        "agenda".to_owned(),
        pai_msgs::SkillTime::Daily {
            time: "08:30".into(),
        },
    )]);
    let mut e = open(disk.clone(), &now(0));
    e.installed(Some(&pages), &now(0)).unwrap();
    let at = now(86_400_000 + 1_800_000);
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    e.installed(Some(&pages), &at).unwrap();
    let notice = due(&e, &at);
    notice.check().unwrap();
    assert_eq!(notice.skill.unwrap().delivery, 2);
    let read = Request::SkillNews {
        store_id: e.store_id().to_owned(),
        after_id: 0,
    };
    let news = e.answer(read, &at).unwrap();
    assert_eq!(news["news"]["delivery"], 1);
    assert_eq!(news["news"]["late_by_ms"], 86_400_000);
}

#[test]
fn full_store_names_every_unscheduled_page_and_fills_a_freed_place() {
    let at = now(0);
    let mut e = open(Disk::default(), &at);
    for _ in 0..MAX_ITEMS {
        set(&mut e, &at, 1);
    }
    let pages = (0..10)
        .map(|n| {
            (
                format!("page-{n}"),
                pai_msgs::SkillTime::Daily {
                    time: "08:30".into(),
                },
            )
        })
        .collect();
    let list = Request::parse(br#"{"op":"unscheduled_skills"}"#).unwrap();
    assert!(list.reads());
    e.installed(Some(&pages), &at).unwrap();
    let status = e.answer(Request::Status {}, &at).unwrap();
    assert_eq!(status["unscheduled_skills"], 10);
    assert!(!status.to_string().contains("page-"));
    let first = e.answer(list.clone(), &at).unwrap();
    assert_eq!(first["confirmed"], true);
    assert_eq!(first["skills"].as_array().unwrap().len(), 8);
    assert_eq!(first["next_after"], "page-7");
    let second = e
        .answer(
            Request::UnscheduledSkills {
                after: Some("page-7".into()),
            },
            &at,
        )
        .unwrap();
    assert_eq!(second["skills"], json!(["page-8", "page-9"]));
    assert!(second.get("next_after").is_none());
    e.installed(None, &at).unwrap();
    let unknown = e.answer(list.clone(), &at).unwrap();
    assert_eq!(unknown["confirmed"], false);
    assert_eq!(unknown["skills"], json!([]));
    let at = now(1000);
    e.tick(&at).unwrap();
    assert_eq!(e.counts(&at).1, MAX_ITEMS);
    ack(&mut e, &at, 1, 1);
    e.installed(Some(&pages), &at).unwrap();
    assert_eq!(e.counts(&at).0, MAX_ITEMS);
    let left = e.answer(list.clone(), &at).unwrap();
    assert_eq!(left["skills"][0], "page-1");
    assert_eq!(
        e.answer(Request::Status {}, &at).unwrap()["unscheduled_skills"],
        9
    );
    e.installed(Some(&std::collections::BTreeMap::new()), &at)
        .unwrap();
    assert!(
        e.answer(Request::Status {}, &at)
            .unwrap()
            .get("unscheduled_skills")
            .is_none()
    );
    assert_eq!(e.answer(list, &at).unwrap()["skills"], json!([]));
}

/// An item as the build in people's homes reads it (`main` of 26 December, schema 2): its text is a string, and
/// it knows three kinds of repeat.
fn read_at_home(item: &Value) -> bool {
    let known = |deadline: &Value| {
        let repeat = &deadline["repeat"];
        repeat.is_null() || ["daily", "weekly", "every"].contains(&repeat["kind"].as_str().unwrap())
    };
    let snooze = item.get("snooze").is_none_or(|s| s.is_null() || known(s));
    item["text"].is_string() && known(&item["deadline"]) && snooze
}

/// A lamp that goes back to the build before keeps its alarms: that one reads the store, sounds what it knows and
/// writes the rest back as it is. With the next update those are there again.
#[test]
fn the_build_before_sounds_the_ordinary_alarms_and_keeps_the_new_kinds() {
    use std::collections::BTreeMap;
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    set(&mut e, &now(0), 60);
    let time = || "08:30".to_owned();
    let weekdays = When::Weekdays {
        time: time(),
        zone: None,
    };
    create(&mut e, &now(0), weekdays.clone());
    schedule_skill(&mut e, &now(0), weekdays);
    let days = pai_msgs::SkillTime::Days {
        time: time(),
        days: vec!["monday".into(), "friday".into()],
    };
    let pages = BTreeMap::from([("agenda".into(), days)]);
    e.installed(Some(&pages), &now(0)).unwrap();
    drop(e);
    let stored = || -> Value {
        let state = disk.0.lock().unwrap();
        serde_json::from_slice(state.bytes.as_ref().unwrap()).unwrap()
    };
    let mut store = stored();
    assert!(store["schema"].as_u64().unwrap() <= 2, "{store}");
    let items = store["items"].as_array().unwrap().clone();
    let (ordinary, new): (Vec<_>, Vec<_>) = items.into_iter().partition(read_at_home);
    assert_eq!((ordinary.len(), new.len()), (1, 3));
    assert_eq!(ordinary[0]["text"], "Call Maria");
    // It has sounded its one, and saved what it can't read as it was.
    store["items"] = json!(new);
    store["last_receipt"] = Value::Null;
    store["revision"] = json!(store["revision"].as_u64().unwrap() + 2);
    disk.0.lock().unwrap().bytes = Some(serde_json::to_vec(&store).unwrap());
    let mut e = open(disk.clone(), &now(1_000));
    assert_eq!((e.unread(), e.set_aside()), (0, None));
    e.installed(Some(&pages), &now(1_000)).unwrap();
    set(&mut e, &now(1_000), 60);
    let kept = stored()["items"].as_array().unwrap()[..3].to_vec();
    assert_eq!(kept, new);
}

#[test]
fn installed_page_on_two_days_has_one_slot_through_friday_and_a_restart() {
    use std::collections::BTreeMap;
    let disk = Disk::default();
    let pages = BTreeMap::from([(
        "agenda".into(),
        pai_msgs::SkillTime::Days {
            time: "08:30".into(),
            days: vec!["monday".into(), "friday".into()],
        },
    )]);
    let schema = || {
        let state = disk.0.lock().unwrap();
        serde_json::from_slice::<Value>(state.bytes.as_ref().unwrap()).unwrap()["schema"].clone()
    };
    let day = |n: u64| now(n * 86_400_000 + 1_800_000);
    let mut e = open(disk.clone(), &now(0));
    e.installed(Some(&pages), &now(0)).unwrap(); // Wednesday
    assert_eq!(schema(), 1);
    assert_eq!(e.next().items.len(), 1);
    let id = e.next().items[0].id;
    for (offset, delivery) in [
        (0, None),
        (1, None),
        (2, Some(1)),
        (3, None),
        (4, None),
        (5, Some(2)),
        (8, None),
        (9, Some(3)),
    ] {
        let at = day(offset);
        e = open(disk.clone(), &at);
        e.installed(Some(&pages), &at).unwrap();
        e.tick(&at).unwrap();
        let notice = due(&e, &at);
        assert!(!notice.missed_skill);
        assert_eq!(
            notice.skill.map(|s| (s.id, s.delivery)),
            delivery.map(|n| (id, n)),
            "day {offset}"
        );
        if let Some(delivery) = delivery {
            e.answer(
                Request::AckSkill {
                    guard: guard(&e),
                    id,
                    delivery,
                },
                &at,
            )
            .unwrap();
        }
    }
    e.installed(Some(&BTreeMap::new()), &day(9)).unwrap();
    assert_eq!(schema(), 1);
}

#[test]
fn installed_page_selected_days_are_checked_and_keep_local_time_across_dst() {
    use pai_schedule::time::{advance, resolve, skill_when};
    let schedule = |days: &[&str]| {
        skill_when(&pai_msgs::SkillTime::Days {
            time: "08:30".into(),
            days: days.iter().map(|d| d.to_string()).collect(),
        })
    };
    for days in [&[][..], &["wed"], &["monday", "monday"], &["yesterday"]] {
        assert!(schedule(days).is_err());
    }
    let when = schedule(&["sunday", "saturday"]).unwrap();
    // In Berlin the clocks go back on Sunday 25 October 2026.
    let sat = resolve(&when, &now(9 * 86_400_000), "Europe/Berlin").unwrap();
    let sun = advance(&sat).unwrap().unwrap();
    assert!(sat.local.starts_with("2026-10-24T08:30"));
    assert!(sun.local.starts_with("2026-10-25T08:30"));
    assert_eq!(sun.unix_ms - sat.unix_ms, 25 * 3_600_000);
    assert!(
        advance(&sun)
            .unwrap()
            .unwrap()
            .local
            .starts_with("2026-10-31T08:30")
    );
}

/// What the talk does itself at a time is offered beside what is only to be said, so neither waits for
/// the other. It keeps who asked and when, over a restart, and whether the lamp was off at its time. An
/// older reader still reads the store, and fails on that one item, so it never says its words.
#[test]
fn what_the_talk_does_itself_is_offered_beside_what_is_to_be_said() {
    const ANA: &str = "p-0123456789abcdef";
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    let schema = || {
        let state = disk.0.lock().unwrap();
        serde_json::from_slice::<Value>(state.bytes.as_ref().unwrap()).unwrap()["schema"].clone()
    };
    set(&mut e, &now(0), 60);
    assert_eq!(schema(), 1);
    let ask = Request::SetYours {
        guard: guard(&e),
        text: "Look up what's on at eight".into(),
        when: When::After { seconds: 60 },
        person: Some(ANA.into()),
    };
    let id = e.answer(ask, &now(0)).unwrap()["id"].as_u64().unwrap();
    assert_eq!(schema(), 1);
    {
        let state = disk.0.lock().unwrap();
        let stored: Value = serde_json::from_slice(state.bytes.as_ref().unwrap()).unwrap();
        assert!(stored["items"][0]["text"].is_string() && stored["items"][1]["text"].is_object());
    }
    let ahead = e.next().items;
    let yours: Vec<bool> = ahead.iter().map(|item| item.yours).collect();
    assert_eq!(yours, [false, true]);
    let mut e = open(disk.clone(), &now(1));
    let at = now(60_000);
    e.tick(&at).unwrap();
    let told = due(&e, &at);
    told.check().unwrap();
    assert_eq!(
        (told.pending, told.yours.len(), told.yours[0].id),
        (1, 1, id)
    );
    let said = told.oldest.unwrap().id;
    assert_ne!(said, id);
    let got = e.answer(Request::Get { id }, &at).unwrap();
    assert_eq!(
        (&got["person"], &got["item"]["you_do_it"]),
        (&json!(ANA), &json!(true))
    );
    assert_eq!(
        (&got["asked_ago_ms"], &got["due_ago_ms"]),
        (&json!(60_000), &json!(0))
    );
    assert_eq!(got["missed"], false);
    let other = e.answer(Request::Get { id: said }, &at).unwrap();
    assert!(other.get("person").is_none() && other["item"].get("you_do_it").is_none());
    ack(&mut e, &at, id, 1);
    let told = due(&e, &at);
    assert!(told.yours.is_empty() && told.oldest.is_some());
    ack(&mut e, &at, said, 1);
    assert!(e.next().items.is_empty());
}

/// What fell due while this part was off is told as missed: the talk then asks, and doesn't do it late.
#[test]
fn what_the_talk_does_itself_is_missed_when_it_fell_due_while_off() {
    let disk = Disk::default();
    let mut e = open(disk.clone(), &now(0));
    e.tick(&now(0)).unwrap();
    let ask = Request::SetYours {
        guard: guard(&e),
        text: "Dim your light".into(),
        when: When::After { seconds: 60 },
        person: None,
    };
    let id = e.answer(ask, &now(0)).unwrap()["id"].as_u64().unwrap();
    drop(e);
    let at = now(90_000);
    let mut e = open(disk, &at);
    e.tick(&at).unwrap();
    assert_eq!(due(&e, &at).yours[0].id, id);
    assert_eq!(e.answer(Request::Get { id }, &at).unwrap()["missed"], true);
}
