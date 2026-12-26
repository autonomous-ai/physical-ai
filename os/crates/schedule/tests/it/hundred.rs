//! "You set a timer, and it tells you": a hundred wishes (`tests/hundred/cases.json`), each with the calls that are
//! right for it, by the names the talk has them (`tools::catalog`), and when it has to ring, written by hand. Here the calls are made on the real tools and engine, by a
//! clock that is moved: what is wrong here stays wrong however well a model understands the words. Whether it does is counted
//! elsewhere, from the same file.
use pai_msgs::{ClockStamp, ScheduleCaller};
use pai_schedule::{
    engine::{Engine, Persistence},
    protocol::{Guard, Request, refusal},
    time::ClockSample,
    tools::Ask,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io,
    rc::Rc,
};

const ZONE: &str = "Europe/Berlin";
const STORE: &str = "0123456789abcdef0123456789abcdef";
const DAY_MS: i64 = 86_400_000;
/// It has been on for a day when a case begins.
const ON_FOR_MS: i64 = DAY_MS;

/// One call of a function, as the talk makes it.
#[derive(Clone, Deserialize)]
struct Call {
    name: String,
    args: Value,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    n: u32,
    kind: String,
    say: String,
    now: String,
    /// Set earlier, each at its time.
    #[serde(default)]
    before: Vec<(String, Call)>,
    calls: Vec<Call>,
    /// When it rings, by the room's clock, and with which words.
    rings: Vec<(String, String)>,
    /// It asks this, instead or as well: for the model's count.
    #[serde(default)]
    asks: Option<String>,
    /// No power from then to then.
    #[serde(default)]
    off: Option<(String, String)>,
    /// Whether it knows the time.
    #[serde(default = "yes")]
    clock: bool,
    /// It is listened to until then: a day after `now`, if nothing else is said.
    #[serde(default)]
    until: Option<String>,
    /// What is due before `now` waits to be said, and is said after it.
    #[serde(default)]
    holds: bool,
    #[serde(default)]
    #[allow(dead_code, reason = "for whoever reads the file")]
    note: Option<String>,
    /// Why it comes out wrong today.
    #[serde(default)]
    wrong: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Default)]
struct Disk(Rc<RefCell<Option<Vec<u8>>>>);
impl Persistence for Disk {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.0.borrow().clone())
    }
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()> {
        *self.0.borrow_mut() = Some(bytes.into());
        Ok(())
    }
}

fn ms(local: &str) -> i64 {
    let at: jiff::civil::DateTime = local.parse().unwrap();
    at.in_tz(ZONE).unwrap().timestamp().as_millisecond()
}

fn local(ms: i64) -> String {
    let at = jiff::Timestamp::from_millisecond(ms).unwrap();
    at.in_tz(ZONE).unwrap().datetime().to_string()
}

/// As the service opens it.
fn open(disk: &Disk, now: &ClockSample) -> Engine<Disk> {
    let mut engine = Engine::open(disk.clone(), ZONE, now, STORE).unwrap();
    engine.allow_every(true);
    engine
}

struct Lamp {
    disk: Disk,
    engine: RefCell<Engine<Disk>>,
    now: Cell<i64>,
    on_since: Cell<i64>,
    knows: bool,
}

impl Lamp {
    fn new(at: i64, knows: bool) -> Self {
        let disk = Disk::default();
        let sample = sample(at, at - ON_FOR_MS, knows);
        Self {
            engine: RefCell::new(open(&disk, &sample)),
            disk,
            now: Cell::new(at),
            on_since: Cell::new(at - ON_FOR_MS),
            knows,
        }
    }

    fn clock(&self) -> ClockSample {
        sample(self.now.get(), self.on_since.get(), self.knows)
    }

    /// The power is back at `at`.
    fn starts(&self, at: i64) {
        self.now.set(at);
        self.on_since.set(at);
        *self.engine.borrow_mut() = open(&self.disk, &self.clock());
    }

    fn ask(&self, request: &Request) -> Value {
        let mut engine = self.engine.borrow_mut();
        engine
            .answer(request.clone(), &self.clock())
            .unwrap_or_else(|error| refusal(error.code, error.message))
    }

    /// The call, as a private room's: why not, if it wasn't done.
    fn call(&self, call: &Call) -> Result<Value, String> {
        let caller = ScheduleCaller {
            everyone: true,
            ..ScheduleCaller::default()
        };
        let ask = |request: &Request| self.ask(request);
        // By the service's own line: a tool it doesn't know the name of is refused there, as on a lamp.
        let line = json!({"op": "call", "name": call.name, "args": call.args, "caller": caller});
        let told = Ask::of(&line).expect("a tool's line").answer(&ask);
        match told["ok"] == true {
            true => Ok(told["result"].clone()),
            false => Err(told["code"].as_str().unwrap_or_default().to_owned()),
        }
    }

    /// Says what is due now, each once: its words.
    fn says(&self) -> Vec<String> {
        let mut said = Vec::new();
        loop {
            let clock = self.clock();
            self.engine.borrow_mut().tick(&clock).unwrap();
            let stamp = ClockStamp {
                clock_id: "room".into(),
                at_us: clock.boot_ms * 1_000,
                sequence: 1,
            };
            let due = self.engine.borrow().due(&clock, stamp, true);
            let Some(notice) = due.oldest else {
                return said;
            };
            let item = self.ask(&Request::Get { id: notice.id });
            said.push(item["item"]["text"].as_str().unwrap().to_owned());
            let guard = Guard {
                store_id: due.store_id,
                revision: due.revision,
                request_id: format!("said-{}", due.revision),
            };
            let (id, delivery) = (notice.id, notice.delivery);
            let told = self.ask(&Request::Ack {
                guard,
                id,
                delivery,
            });
            assert_eq!(told["ok"], true, "{told}");
        }
    }

    /// Everything it says until `until`, with its time.
    fn runs(&self, until: i64, off: Option<(i64, i64)>) -> Vec<(String, String)> {
        let mut said = Vec::new();
        let mut off = off;
        loop {
            said.extend(
                self.says()
                    .into_iter()
                    .map(|text| (local(self.now.get()), text)),
            );
            let next = self.engine.borrow().next();
            let next = next.items.first().map_or(i64::MAX, |item| item.due_unix_ms);
            if let Some((_, back)) = off.filter(|(from, _)| next >= *from) {
                off = None;
                self.starts(back);
                continue;
            }
            if next > until {
                return said;
            }
            assert!(next > self.now.get(), "it is due and isn't said");
            self.now.set(next);
        }
    }
}

fn sample(at: i64, on_since: i64, knows: bool) -> ClockSample {
    ClockSample {
        unix_ms: at,
        boot_ms: u64::try_from(at - on_since).unwrap(),
        boot_id: format!("boot-{on_since}"),
        wall_trusted: knows,
    }
}

/// What it says after the words, and what was refused.
fn plays(case: &Case) -> (Vec<(String, String)>, Vec<String>) {
    let now = ms(&case.now);
    let first = case.before.first().map_or(now, |(at, _)| ms(at));
    let lamp = Lamp::new(first, case.clock);
    let mut refused = Vec::new();
    for (at, args) in &case.before {
        lamp.now.set(ms(at));
        lamp.call(args).unwrap();
    }
    if !case.holds {
        lamp.runs(now, None);
    }
    lamp.now.set(now);
    for args in &case.calls {
        match lamp.call(args) {
            Ok(done) if done["moved"] == false || done["cancelled"] == false => {
                refused.push(done["next"].as_str().unwrap_or_default().to_owned());
            }
            Ok(_) => {}
            Err(why) => refused.push(why),
        }
    }
    let until = case.until.as_deref().map_or(now + DAY_MS * 3 / 2, ms);
    let off = case.off.as_ref().map(|(from, to)| (ms(from), ms(to)));
    (lamp.runs(until, off), refused)
}

/// The ten requests on #12992, comment 8101678499. These are the intended
/// calls. Only a separate run with the talk model can count comprehension.
#[test]
fn skip_only_the_requested_water_times_and_list_the_same_series() {
    let start = ms("2026-12-28T08:00:00");
    for (args, omitted) in [
        (json!({"text":"water","day":"today"}), vec![0]),
        (json!({"id":1,"day":"today"}), vec![0]),
        (json!({"id":1,"day":"tomorrow"}), vec![1]),
        (json!({"id":1,"day":"wednesday"}), vec![2]),
        (
            json!({"text":"water","day":"this_week"}),
            vec![0, 1, 2, 3, 4, 5, 6],
        ),
        (
            json!({"id":1,"day":"today","through":"friday"}),
            vec![0, 1, 2, 3, 4],
        ),
        (json!({"id":1,"day":"next"}), vec![0]),
        (json!({"id":1,"day":"today","time":"10:00"}), vec![0]),
        (
            json!({"text":"water","day":"tuesday","through":"wednesday"}),
            vec![1, 2],
        ),
        (json!({"text":"water","day":"2026-12-30"}), vec![2]),
    ] {
        let lamp = Lamp::new(start, true);
        let call = |name: &str, args: Value| {
            lamp.call(&Call {
                name: name.into(),
                args,
            })
            .unwrap()
        };
        for (text, time) in [("water", "10:00"), ("vitamins", "09:00")] {
            call(
                "repeat_reminder",
                json!({"text":text,"time":time,"every":"daily"}),
            );
        }
        call("set_timer", json!({"text":"tea","seconds":180}));
        let saved = call("skip_reminder", args.clone());
        assert_eq!(saved["status"], "committed", "{args}");
        let list = call("list_reminders", json!({}));
        let water = &list["items"][0];
        assert_eq!(water["id"], 1);
        assert!(water["skipped"].is_array());
        assert_eq!(water["skipped"], saved["skipped"]);
        let mut expected = vec![(local(start + 180_000), "tea".to_owned())];
        for day in 0..8 {
            let morning = start + day * DAY_MS;
            expected.push((local(morning + 3_600_000), "vitamins".to_owned()));
            if !omitted.contains(&day) {
                expected.push((local(morning + 7_200_000), "water".to_owned()));
            }
        }
        assert_eq!(lamp.runs(start + 8 * DAY_MS, None), expected, "{args}");
    }
}

#[test]
fn skip_after_the_last_reminder_in_a_day_or_week_reports_the_next_without_a_write() {
    for (every, day, next) in [
        ("daily", "today", "2026-12-29T10:00:00"),
        ("weekly", "this_week", "2027-01-04T10:00:00"),
    ] {
        let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
        let call = |name: &str, args: Value| {
            lamp.call(&Call {
                name: name.into(),
                args,
            })
            .unwrap()
        };
        let mut args = json!({"text":"water","time":"10:00","every":every});
        if every == "weekly" {
            args["weekday"] = json!("monday");
        }
        call("repeat_reminder", args);
        let evening = ms("2026-12-28T19:00:00");
        assert_eq!(lamp.runs(evening, None).len(), 1);
        lamp.now.set(evening);
        let revision = lamp.engine.borrow().revision();
        let reply = call("skip_reminder", json!({"id":1,"day":day}));
        assert_eq!(reply["status"], "unchanged", "{reply}");
        assert_eq!(reply["skipped"], false);
        assert_eq!(reply["due_unix_ms"], ms(next));
        assert_eq!(reply["clock"], "10:00");
        assert_eq!(lamp.engine.borrow().revision(), revision);
        assert_eq!(
            lamp.runs(ms(next), None),
            vec![(next.to_owned(), "water".to_owned())]
        );
    }
}

#[test]
fn a_return_day_is_outside_the_break_even_across_new_year_and_a_clock_change() {
    for (now, back, last, next) in [
        (
            "2026-12-28T08:00:00",
            "friday",
            "Thursday 2026-12-31",
            "2027-01-01T10:00:00",
        ),
        (
            "2026-12-28T08:00:00",
            "wednesday",
            "Tuesday 2026-12-29",
            "2026-12-30T10:00:00",
        ),
        (
            "2026-03-28T08:00:00",
            "2026-03-30",
            "Sunday 2026-03-29",
            "2026-03-30T10:00:00",
        ),
    ] {
        let lamp = Lamp::new(ms(now), true);
        let call = |name: &str, args: Value| {
            lamp.call(&Call {
                name: name.into(),
                args,
            })
            .unwrap()
        };
        call(
            "repeat_reminder",
            json!({"text":"water","time":"10:00","every":"daily"}),
        );
        let answer = call(
            "skip_reminder",
            json!({"id":1,"day":"today","back_on":back}),
        );
        assert_eq!(answer["last_silent_day"], last);
        assert_eq!(answer["due_unix_ms"], ms(next));
        lamp.starts(ms(now));
        assert_eq!(
            lamp.runs(ms(next), None),
            [(next.to_owned(), "water".to_owned())]
        );
    }
}

#[test]
fn a_return_day_cannot_also_be_an_inclusive_end_a_time_or_a_restore() {
    let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
    let call = |name: &str, args: Value| {
        lamp.call(&Call {
            name: name.into(),
            args,
        })
    };
    call(
        "repeat_reminder",
        json!({"text":"water","time":"10:00","every":"daily"}),
    )
    .unwrap();
    let revision = lamp.engine.borrow().revision();
    for args in [
        json!({"id":1,"day":"today","back_on":"friday","through":"friday"}),
        json!({"id":1,"day":"today","back_on":"today"}),
        json!({"id":1,"day":"today","back_on":"friday","restore":true}),
        json!({"id":1,"day":"today","back_on":"friday","time":"10:00"}),
        json!({"id":1,"day":"next","back_on":"friday"}),
        json!({"id":1,"day":"this_week","back_on":"friday"}),
    ] {
        assert!(call("skip_reminder", args.clone()).is_err(), "{args}");
        assert_eq!(lamp.engine.borrow().revision(), revision);
    }
    assert_eq!(lamp.runs(ms("2026-12-28T10:00:00"), None).len(), 1);
}

#[test]
fn the_answer_names_the_end_of_this_pause_even_with_other_dates_left_out() {
    for (last, named, next) in [
        ("thursday", "Thursday 2026-12-31", "2027-01-01T10:00:00"),
        ("friday", "Friday 2027-01-01", "2027-01-02T10:00:00"),
    ] {
        let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
        let call = |name: &str, args: Value| {
            lamp.call(&Call {
                name: name.into(),
                args,
            })
            .unwrap()
        };
        call(
            "repeat_reminder",
            json!({"text":"water","time":"10:00","every":"daily"}),
        );
        // A later exception already exists. Today's next ring is before it.
        let future = call("skip_reminder", json!({"id":1,"day":"sunday"}));
        assert_eq!(future["last_silent_day"], "Sunday 2027-01-03");
        assert_eq!(future["due_unix_ms"], ms("2026-12-28T10:00:00"));
        let pause = call(
            "skip_reminder",
            json!({"id":1,"day":"today","through":last}),
        );
        assert_eq!(pause["last_silent_day"], named);
        assert!(pause.get("say").is_none());
        assert_eq!(
            pause["message"],
            format!("The last day off for this reminder is {named}. The series continues.")
        );
        assert_eq!(pause["due_unix_ms"], ms(next));
        let back = call(
            "skip_reminder",
            json!({"id":1,"day":"wednesday","restore":true}),
        );
        assert!(back.get("last_silent_day").is_none());
        let single = call("skip_reminder", json!({"id":1,"day":"next"}));
        assert!(single.get("last_silent_day").is_none());
        assert!(
            single["message"]
                .as_str()
                .unwrap()
                .contains("Wednesday 2026-12-30 at 10:00")
        );
        assert_eq!(
            lamp.runs(ms(next), None),
            [(next.to_owned(), "water".to_owned())]
        );
    }
}

#[test]
fn restore_one_day_in_a_break_keeps_the_other_days_quiet_across_restart() {
    let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
    let call = |name: &str, args: Value| {
        lamp.call(&Call {
            name: name.into(),
            args,
        })
        .unwrap()
    };
    call(
        "repeat_reminder",
        json!({"text":"water","time":"10:00","every":"daily"}),
    );
    call(
        "skip_reminder",
        json!({"id":1,"day":"today","through":"friday"}),
    );
    lamp.starts(ms("2026-12-28T09:00:00"));
    let restored = call(
        "skip_reminder",
        json!({"text":"water","day":"wednesday","restore":true}),
    );
    assert_eq!(restored["restored"], true, "{restored}");
    assert_eq!(restored["id"], 1);
    assert_eq!(
        restored["skipped"],
        json!([{"from":"2026-12-28","through":"2026-12-29"},{"from":"2026-12-31","through":"2027-01-01"}])
    );
    lamp.starts(ms("2026-12-29T12:00:00"));
    assert_eq!(
        lamp.runs(ms("2027-01-02T11:00:00"), None),
        vec![
            ("2026-12-30T10:00:00".to_owned(), "water".to_owned()),
            ("2027-01-02T10:00:00".to_owned(), "water".to_owned()),
        ]
    );
}

#[test]
fn restoring_wednesday_then_tuesday_keeps_both_after_a_restart() {
    let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
    let call = |name: &str, args: Value| {
        lamp.call(&Call {
            name: name.into(),
            args,
        })
        .unwrap()
    };
    call(
        "repeat_reminder",
        json!({"text":"water","time":"10:00","every":"daily"}),
    );
    call(
        "skip_reminder",
        json!({"id":1,"day":"today","through":"friday"}),
    );
    lamp.now.set(ms("2026-12-28T11:00:00"));
    for (day, next) in [
        ("wednesday", "2026-12-30T10:00:00"),
        ("tomorrow", "2026-12-29T10:00:00"),
    ] {
        let reply = call("skip_reminder", json!({"id":1,"day":day,"restore":true}));
        assert_eq!(reply["restored"], true, "{day}: {reply}");
        assert_eq!(reply["due_unix_ms"], ms(next));
    }
    lamp.starts(ms("2026-12-28T11:01:00"));
    assert_eq!(
        lamp.runs(ms("2027-01-02T11:00:00"), None),
        [
            "2026-12-29T10:00:00",
            "2026-12-30T10:00:00",
            "2027-01-02T10:00:00"
        ]
        .map(|at| (at.to_owned(), "water".to_owned()))
    );
}

/// Every nonempty ordered subset of Tuesday through Friday (64 plays).
/// Reopening after every request also catches a good in-memory projection
/// backed by a deadline that has already passed an earlier skipped day.
#[test]
fn a_day_can_be_put_back_in_any_order_within_a_break() {
    fn play(order: &mut Vec<usize>) -> usize {
        let days = ["tuesday", "wednesday", "thursday", "friday"];
        let mut count = 0;
        for i in 0..days.len() {
            if order.contains(&i) {
                continue;
            }
            order.push(i);
            let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
            let call = |name: &str, args: Value| {
                lamp.call(&Call {
                    name: name.into(),
                    args,
                })
                .unwrap()
            };
            call(
                "repeat_reminder",
                json!({"text":"water","time":"10:00","every":"daily"}),
            );
            call(
                "skip_reminder",
                json!({"id":1,"day":"today","through":"friday"}),
            );
            let monday = ms("2026-12-28T11:00:00");
            lamp.now.set(monday);
            let tuesday = ms("2026-12-29T10:00:00");
            let saturday = tuesday + 4 * DAY_MS;
            let mut expected = vec![(local(saturday), "water".to_owned())];
            for &back in order.iter() {
                let reply = call(
                    "skip_reminder",
                    json!({"id":1,"day":days[back],"restore":true}),
                );
                assert_eq!(reply["restored"], true, "{order:?}: {reply}");
                expected.push((local(tuesday + back as i64 * DAY_MS), "water".to_owned()));
                lamp.starts(monday);
                assert_eq!(lamp.engine.borrow().next().items.len(), 1);
            }
            expected.sort();
            assert_eq!(lamp.runs(saturday, None), expected, "{order:?}");
            count += 1 + play(order);
            order.pop();
        }
        count
    }
    assert_eq!(play(&mut Vec::new()), 64);
}

#[test]
fn restoring_a_minute_series_after_a_week_starts_at_the_next_minute() {
    let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
    let call = |name: &str, args: Value| {
        lamp.call(&Call {
            name: name.into(),
            args,
        })
        .unwrap()
    };
    call(
        "repeat_reminder",
        json!({"text":"water","every":"interval","minutes":1}),
    );
    call(
        "skip_reminder",
        json!({"id":1,"day":"today","through":"2027-01-08"}),
    );
    lamp.starts(ms("2027-01-04T11:30:01"));
    let wed = call(
        "skip_reminder",
        json!({"id":1,"day":"wednesday","restore":true}),
    );
    assert_eq!(wed["due_unix_ms"], ms("2027-01-06T00:00:00"), "{wed}");
    let today = call(
        "skip_reminder",
        json!({"id":1,"day":"today","restore":true}),
    );
    assert_eq!(today["due_unix_ms"], ms("2027-01-04T11:31:00"), "{today}");
    lamp.starts(ms("2027-01-04T11:30:30"));
    assert_eq!(
        lamp.runs(ms("2027-01-04T11:31:30"), None),
        vec![("2027-01-04T11:31:00".to_owned(), "water".to_owned())]
    );
}

#[test]
fn restore_today_after_all_puts_back_only_future_times() {
    let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
    let call = |name: &str, args: Value| {
        lamp.call(&Call {
            name: name.into(),
            args,
        })
        .unwrap()
    };
    call(
        "repeat_reminder",
        json!({"text":"water","every":"interval","hours":1}),
    );
    call("skip_reminder", json!({"id":1,"day":"today"}));
    lamp.starts(ms("2026-12-28T11:30:00"));
    let restored = call(
        "skip_reminder",
        json!({"id":1,"day":"today","restore":true}),
    );
    assert_eq!(restored["restored"], true, "{restored}");
    assert_eq!(restored["skipped"], json!([]));
    assert_eq!(restored["due_unix_ms"], ms("2026-12-28T12:00:00"));
    let again = call(
        "skip_reminder",
        json!({"id":1,"day":"today","restore":true}),
    );
    assert_eq!(again["status"], "unchanged");
    lamp.starts(ms("2026-12-28T11:45:00"));
    assert_eq!(
        lamp.runs(ms("2026-12-28T12:30:00"), None),
        vec![("2026-12-28T12:00:00".to_owned(), "water".to_owned())]
    );
}

#[test]
fn skip_dates_still_fit_beside_a_full_label_or_are_refused_before_commit() {
    let lamp = Lamp::new(ms("2026-12-28T08:00:00"), true);
    let call = |name: &str, args: Value| {
        lamp.call(&Call {
            name: name.into(),
            args,
        })
    };
    let label = "\\".repeat(pai_schedule::engine::MAX_TEXT_BYTES);
    call(
        "repeat_reminder",
        json!({"text":label,"time":"10:00","every":"daily"}),
    )
    .unwrap();
    for day in 1..=25 {
        let result = call(
            "skip_reminder",
            json!({"id":1,"day":format!("2027-01-{day:02}"),"time":"10:00"}),
        );
        if day == 25 {
            assert_eq!(result.unwrap_err(), "skips_full");
        } else {
            assert_eq!(result.unwrap()["status"], "committed");
        }
    }
    let list = call("list_reminders", json!({})).unwrap();
    assert_eq!(list["items"][0]["text"], label);
    assert_eq!(list["items"][0]["skipped"].as_array().unwrap().len(), 24);
}

#[test]
fn a_hundred_wishes_ring_when_they_should_but_for_those_known_to_be_wrong() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("../hundred/cases.json")).unwrap();
    assert_eq!(cases.len(), 100);
    let (mut right, mut other) = (BTreeMap::new(), Vec::new());
    for case in &cases {
        let (mut said, refused) = plays(case);
        let mut rings = case.rings.clone();
        said.sort();
        rings.sort();
        let good = said == rings;
        *right.entry(case.kind.as_str()).or_insert(0) += u32::from(good);
        if good {
            assert!(case.asks.is_some() || !case.calls.is_empty() || case.rings.is_empty());
        } else {
            println!(
                "{} {:?}: it says {said:?}, not {rings:?}; refused: {refused:?}",
                case.n, case.say
            );
        }
        if good != case.wrong.is_none() {
            other.push(case.n);
        }
    }
    println!("right: {right:?}");
    assert_eq!(other, [0; 0], "not as the file has it");
}

/// The same hundred with the calls a model made, judged by when it rings and not by how it was asked for: `CALLS` names a file
/// `[{"n": 1, "calls": [{"name": "set_timer", "args": {…}}]}, …]`, any number of runs. Those that have to ask something are right here if they
/// set nothing; whether the question was a good one is for a reader.
#[test]
#[ignore = "reads the calls a model made, from the file CALLS names"]
fn the_calls_a_model_made_ring_when_they_should() {
    #[derive(Deserialize)]
    struct Made {
        n: u32,
        calls: Vec<Call>,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!("../hundred/cases.json")).unwrap();
    let made = std::fs::read(std::env::var_os("CALLS").expect("CALLS names no file")).unwrap();
    let made: Vec<Made> = serde_json::from_slice(&made).unwrap();
    let mut counts: BTreeMap<&str, [u32; 2]> = BTreeMap::new();
    for made in made {
        let mut case = cases[made.n as usize - 1].clone();
        case.calls = made.calls;
        let (mut said, refused) = plays(&case);
        case.rings.sort();
        said.sort();
        let at = |rings: &[(String, String)]| -> Vec<String> {
            rings.iter().map(|(at, _)| at.clone()).collect()
        };
        // The words of a label are the model's own.
        let good = at(&said) == at(&case.rings);
        let count = counts.entry(&cases[made.n as usize - 1].kind).or_default();
        count[usize::from(!good)] += 1;
        if !good {
            println!(
                "{} {:?}: rings {said:?}, not {:?}; refused: {refused:?}",
                case.n, case.say, case.rings
            );
        }
    }
    println!("right, wrong: {counts:?}");
}
