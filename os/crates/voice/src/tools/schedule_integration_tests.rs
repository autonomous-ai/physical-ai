//! Real Voice routing and Schedule's own tools and engine, isolated in this
//! process behind a fixture socket. No provider, account, audio or lamp is used.
use super::{tests::VOLUME, *};
use pai_schedule::{
    engine::{Engine, Persistence},
    protocol::{Guard, Request, refusal},
    time::{ClockSample, When},
    tools::Ask,
};
use std::{
    fs, io,
    os::unix::{fs::DirBuilderExt, net::UnixListener},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
};

const STORE: &str = "0123456789abcdef0123456789abcdef";
const WALL: i64 = 1_791_964_800_000;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let path = fs::canonicalize("/tmp").unwrap().join(format!(
            "vs-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[derive(Default)]
struct Memory(Option<Vec<u8>>);
impl Persistence for Memory {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.0.clone())
    }
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.0 = Some(bytes.to_vec());
        Ok(())
    }
}
fn sample(ms: u64) -> ClockSample {
    ClockSample {
        unix_ms: WALL + ms as i64,
        boot_ms: ms,
        boot_id: "fixture-boot".into(),
        wall_trusted: true,
    }
}
/// The engine on a store in memory, shared with the socket's worker.
#[derive(Clone)]
struct Store {
    engine: Arc<Mutex<Engine<Memory>>>,
    clock: Arc<AtomicU64>,
    lose_mutation: Arc<AtomicBool>,
    calls: Arc<Mutex<Vec<Request>>>,
}
impl Store {
    /// `request` done, and whether its reply is lost.
    fn answer(&self, request: &Request) -> (Value, bool) {
        self.calls.lock().unwrap().push(request.clone());
        let reply = self
            .engine
            .lock()
            .unwrap()
            .answer(request.clone(), &sample(self.clock.load(Ordering::Acquire)))
            .unwrap_or_else(|error| refusal(error.code, error.message));
        let lost = request.guard().is_some() && self.lose_mutation.swap(false, Ordering::AcqRel);
        (reply, lost)
    }
}
struct Schedule(Store);
impl std::ops::Deref for Schedule {
    type Target = Store;
    fn deref(&self) -> &Store {
        &self.0
    }
}
impl Schedule {
    fn new() -> Self {
        Self(Store {
            engine: Arc::new(Mutex::new(
                Engine::open(Memory::default(), "Etc/UTC", &sample(0), STORE).unwrap(),
            )),
            clock: Arc::new(AtomicU64::new(0)),
            lose_mutation: Arc::new(AtomicBool::new(false)),
            calls: Arc::new(Mutex::new(Vec::new())),
        })
    }
    fn store(&self) -> Store {
        self.0.clone()
    }
    fn populate(&self, count: usize, text: &str) {
        let mut engine = self.engine.lock().unwrap();
        for index in 0..count {
            let guard = Guard {
                store_id: engine.store_id().into(),
                revision: engine.revision(),
                request_id: format!("fixture-{index}"),
            };
            engine
                .answer(
                    Request::Set {
                        wake: false,
                        remind: false,
                        person: None,
                        guard,
                        text: text.into(),
                        when: When::After { seconds: 60 },
                    },
                    &sample(0),
                )
                .unwrap();
        }
    }
}
/// Schedule's tools at the voice's own stand-in socket, on `schedule`'s store.
struct Tools {
    root: Temp,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Tools {
    fn new(schedule: &Schedule) -> Self {
        let root = Temp::new();
        let listener = UnixListener::bind(root.0.join(CALL_SOCKET)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let store = schedule.store();
        let worker = thread::spawn(move || {
            while !flag.load(Ordering::Acquire) {
                let mut stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(error) => panic!("fixture accept: {error}"),
                };
                stream.set_nonblocking(false).unwrap();
                let mut line = String::new();
                BufReader::new(&mut stream).read_line(&mut line).unwrap();
                let ask = Ask::of(&serde_json::from_str(&line).unwrap()).unwrap();
                let lost = std::cell::Cell::new(false);
                let answer = ask.answer(&|request| {
                    let (reply, gone) = store.answer(request);
                    lost.set(lost.get() || gone);
                    reply
                });
                let answer = if lost.get() {
                    ask.unanswered(true)
                } else {
                    answer
                };
                let _ = writeln!(stream, "{answer}");
            }
        });
        Self {
            root,
            stop,
            worker: Some(worker),
        }
    }
    fn settings(&self, enabled: bool) -> Settings {
        Settings {
            exec: Some(self.root.0.clone()),
            schedule_tools: enabled,
            ..Settings::default()
        }
    }
    /// A call from the owner's own line, nobody sure who set it: it hears
    /// and changes the reminders set with no person (#4527's P2).
    fn call(&self, name: &str, args: Value) -> (Value, bool) {
        let Route::Schedule(path) = route(&self.settings(true), name) else {
            panic!("wrong Voice route")
        };
        ask_schedule_for(
            &path,
            &ToolCall {
                id: "provider-call".into(),
                name: name.into(),
                args,
            },
            ASK_DEADLINE,
            Some(&json!({"asker":{"owner":true}})),
            Some(1),
        )
    }
    /// A call run as the voice runs it, on `lease`'s line.
    fn call_on(&self, name: &str, args: Value, lease: &crate::memory_scope::ScopeLease) -> Value {
        let route = route(&self.settings(true), name);
        let call = ToolCall {
            id: "provider-call".into(),
            name: name.into(),
            args,
        };
        run_call_routed(&route, &call, lease.key().request, true, Some(lease), false)
            .1
            .0
    }
}
impl Drop for Tools {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap();
    }
}

#[test]
fn every_voice_route_reaches_schedules_own_tools_and_returns_its_resolved_results() {
    let schedule = Schedule::new();
    let tools = Tools::new(&schedule);
    let declared = declared(&tools.settings(true));
    assert_eq!(
        declared
            .iter()
            .map(|tool| tool.name.as_str())
            .collect::<Vec<_>>(),
        VOLUME
            .into_iter()
            .chain(SCHEDULE_NAMES)
            .chain([
                pai_schedule::tools::MOVE,
                pai_schedule::tools::CHANGE_TIMER,
                pai_schedule::tools::SKIP
            ])
            .collect::<Vec<_>>()
    );
    assert!(declared.iter().all(|tool| tool.validate().is_ok()));
    for (name, args) in [
        ("set_timer", json!({"text":"Tea","seconds":1})),
        (
            "set_reminder",
            json!({"text":"Meeting","time":"09:00","day":"tomorrow","zone":"Asia/Ho_Chi_Minh"}),
        ),
        (
            "repeat_reminder",
            json!({"text":"Stretch","time":"12:00","every":"weekly","weekday":"monday","zone":"Etc/UTC"}),
        ),
    ] {
        let (told, received) = tools.call(name, args);
        assert!(received && sendable(&told), "{name}: {told}");
        assert_eq!(told["status"], "committed");
        assert!(told["local"].as_str().is_some());
    }
    let (listed, received) = tools.call("list_reminders", json!({}));
    assert!(received && sendable(&listed));
    assert_eq!(listed["items"].as_array().unwrap().len(), 3);
    let (skipped, received) = tools.call("skip_reminder", json!({"id":3,"day":"next"}));
    assert!(received && sendable(&skipped), "{skipped}");
    assert_eq!(skipped["status"], "committed");
    assert_eq!(skipped["id"], 3);
    assert_eq!(skipped["skipped"][0]["time"], "12:00");
    schedule.clock.store(1000, Ordering::Release);
    let (snoozed, received) = tools.call("snooze_reminder", json!({"id":1,"seconds":120}));
    assert!(received && sendable(&snoozed));
    assert_eq!(snoozed["delivery"], 2);
    assert_eq!(snoozed["due_unix_ms"], WALL + 121_000);
    let (cancelled, received) = tools.call("cancel_reminder", json!({"id":2}));
    assert!(received && sendable(&cancelled));
    assert_eq!(cancelled["cancelled"], true);
    let calls = schedule.calls.lock().unwrap();
    assert_eq!(
        calls
            .iter()
            .filter(|r| matches!(r, Request::Set { .. }))
            .count(),
        3
    );
    assert_eq!(
        calls
            .iter()
            .filter(|r| matches!(r, Request::Snooze { .. }))
            .count(),
        1
    );
    assert_eq!(
        calls
            .iter()
            .filter(|r| matches!(r, Request::Cancel { .. }))
            .count(),
        1
    );
    assert!(!calls.iter().any(|r| matches!(r, Request::Ack { .. })));
}

#[test]
fn voice_off_declares_no_schedule_function_and_never_routes_schedule_calls() {
    let schedule = Schedule::new();
    let tools = Tools::new(&schedule);
    let off = tools.settings(false);
    assert!(declared(&off).iter().all(|tool| is_volume_tool(&tool.name)));
    for tool in pai_schedule::tools::catalog() {
        assert_eq!(route(&off, tool.name), Route::Nobody);
    }
    assert!(schedule.calls.lock().unwrap().is_empty());
}

#[test]
fn voice_receives_unknown_for_a_lost_durable_mutation_reply_then_can_read_current_items() {
    let schedule = Schedule::new();
    let tools = Tools::new(&schedule);
    schedule.lose_mutation.store(true, Ordering::Release);
    let (told, received) = tools.call(
        "set_timer",
        json!({"text":"Private tea reminder","seconds":60}),
    );
    assert!(
        received,
        "Schedule returned its explicit uncertainty envelope"
    );
    assert!(
        told["error"]
            .as_str()
            .unwrap()
            .contains("may have happened")
    );
    assert!(!told.to_string().contains("Private tea reminder"));
    assert!(sendable(&told));
    let (listed, received) = tools.call("list_reminders", json!({}));
    assert!(received);
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
    assert_eq!(listed["items"][0]["text"], "Private tea reminder");
    assert_eq!(
        schedule
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|r| matches!(r, Request::Set { .. }))
            .count(),
        1
    );
}

#[test]
fn voice_keeps_all_escaped_list_text_across_explicit_sendable_pages() {
    let schedule = Schedule::new();
    let label = "\"\\".repeat(150);
    schedule.populate(8, &label);
    let tools = Tools::new(&schedule);
    let mut cursor = 0;
    let mut ids = Vec::new();
    for _ in 0..8 {
        let (told, received) = tools.call("list_reminders", json!({"after_id":cursor}));
        assert!(received && sendable(&told));
        for item in told["items"].as_array().unwrap() {
            assert_eq!(item["text"], label);
            ids.push(item["id"].as_u64().unwrap());
        }
        let Some(next) = told["next_after_id"].as_u64() else {
            assert_eq!(told["complete"], true);
            break;
        };
        assert!(next > cursor);
        assert_eq!(told["complete"], false);
        cursor = next;
    }
    assert_eq!(ids, (1..=8).collect::<Vec<u64>>());
    assert!(
        schedule.calls.lock().unwrap().len() > 1,
        "escaped labels must use explicit pages"
    );
}

#[test]
fn schedules_tools_reject_malformed_model_arguments_without_schedule_ipc() {
    let schedule = Schedule::new();
    let tools = Tools::new(&schedule);
    for (name, args) in [
        ("set_timer", json!({"text":"Tea","seconds":1,"guard":{}})),
        ("set_reminder", json!({"text":"Meeting","time":"25:00"})),
        (
            "repeat_reminder",
            json!({"text":"Stretch","time":"12:00","every":"weekly"}),
        ),
        ("list_reminders", json!({"pending_only":"yes"})),
        ("cancel_reminder", json!({"id":0})),
        ("snooze_reminder", json!({"id":1,"seconds":0})),
    ] {
        let (told, received) = tools.call(name, args);
        assert!(received && sendable(&told));
        assert!(told["error"].as_str().is_some());
    }
    assert!(schedule.calls.lock().unwrap().is_empty());
}

/// #4527's P2 through the voice's own route: each line's caller is its
/// scope's, so two people each asking "my reminders" hear their own, an
/// unknown face hears none, and a guest's cancel by the other's id is
/// refused as no longer active. A short timer set by nobody is every
/// line's (option 1 on #4656's after-merge P2): the room's line hears and
/// cancels the one it set.
#[test]
fn voice_lines_hear_and_cancel_only_their_own_reminders() {
    use crate::memory_scope::{RequestKey, RequestScope, ScopeSnapshot};
    let schedule = Schedule::new();
    let tools = Tools::new(&schedule);
    let line = |snapshot: ScopeSnapshot, request: u64| {
        RequestScope::new(
            RequestKey {
                worker: pai_turn_owner::BootId::new([5; 16]).unwrap(),
                session: 1,
                request,
            },
            snapshot,
        )
    };
    let ann = line(ScopeSnapshot::of("Ann"), 1);
    let bo = line(ScopeSnapshot::of("Bo"), 2);
    let unknown = line(ScopeSnapshot::room(), 3);
    // Reminders, at 08:10, 600 s after `WALL`: a short timer set by nobody
    // is every line's.
    let set = tools.call_on(
        "set_reminder",
        json!({"text":"Ann's pills","time":"08:10"}),
        &ann.lease(),
    );
    assert_eq!(set["status"], "committed", "{set}");
    let set = tools.call_on(
        "set_reminder",
        json!({"text":"Bo's call","time":"08:10"}),
        &bo.lease(),
    );
    assert_eq!(set["status"], "committed", "{set}");
    let texts = |told: Value| -> Vec<String> {
        told["items"]
            .as_array()
            .unwrap_or_else(|| panic!("{told}"))
            .iter()
            .map(|i| i["text"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        texts(tools.call_on("list_reminders", json!({}), &ann.lease())),
        ["Ann's pills"]
    );
    assert_eq!(
        texts(tools.call_on("list_reminders", json!({}), &bo.lease())),
        ["Bo's call"]
    );
    assert!(texts(tools.call_on("list_reminders", json!({}), &unknown.lease())).is_empty());
    let refused = tools.call_on("cancel_reminder", json!({"id":1}), &bo.lease());
    assert!(
        refused.to_string().contains("no longer active"),
        "{refused}"
    );
    let cancelled = tools.call_on("cancel_reminder", json!({"id":1}), &ann.lease());
    assert_eq!(cancelled["cancelled"], true, "{cancelled}");
    // At the stove, no face seen: the room's line finds the timer it set,
    // and cancels it, and still hears none of the reminders.
    let set = tools.call_on(
        "set_timer",
        json!({"text":"Pasta","seconds":600}),
        &unknown.lease(),
    );
    assert_eq!(set["status"], "committed", "{set}");
    assert_eq!(
        texts(tools.call_on("list_reminders", json!({}), &unknown.lease())),
        ["Pasta"]
    );
    let pasta = set["id"].as_u64().unwrap();
    let cancelled = tools.call_on("cancel_reminder", json!({"id":pasta}), &unknown.lease());
    assert_eq!(cancelled["cancelled"], true, "{cancelled}");
}
