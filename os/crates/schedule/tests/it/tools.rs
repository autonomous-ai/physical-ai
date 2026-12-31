//! What a person asks of their timers and reminders, on a real Schedule service with a private
//! store and an injected clock, and on a scripted store.
use pai_schedule::{
    client,
    protocol::Request,
    runtime::{Clock, Config},
    time::ClockSample,
    tools::{self, Ask, HIDDEN, MAX_RESULT_BYTES, NAMES, catalog},
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    fs,
    io::{self, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// How long a test against the real Schedule service waits for one reply.
const REAL_WAIT: Duration = Duration::from_secs(10);
const STORE: &str = "0123456789abcdef0123456789abcdef";
const WALL: i64 = 1_791_964_800_000;
fn root() -> tempfile::TempDir {
    let root = tempfile::Builder::new()
        .prefix("as-")
        // Leave room for schedule/call/request/subs/service.sock on macOS.
        .tempdir_in(fs::canonicalize("/tmp").unwrap())
        .unwrap();
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
    root
}
fn wait(mut predicate: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !predicate() {
        assert!(Instant::now() < until, "fixture did not become ready");
        thread::sleep(Duration::from_millis(5));
    }
}
fn ask(path: &Path, value: Value) -> Value {
    client::exchange(path, &value, Instant::now() + Duration::from_secs(5)).unwrap()
}
/// Where a person's asks go: a real service, or a script in the store's place.
enum Actions<'a> {
    Service(PathBuf),
    Script(&'a Script),
}
impl Actions<'_> {
    /// A call from the owner's own line, nobody sure who set it: it hears
    /// and changes the reminders set with no person (#4527's P2).
    fn call(&self, name: &str, args: Value) -> Value {
        self.call_as(name, args, json!({"asker":{"owner":true}}))
    }
    /// The app's call: every item, whoever set it.
    fn app(&self, name: &str, args: Value) -> Value {
        self.call_as(name, args, json!({"everyone":true}))
    }
    fn call_as(&self, name: &str, args: Value, caller: Value) -> Value {
        self.raw(json!({"op":"call","name":name,"args":args,"caller":caller}))
    }
    fn raw(&self, value: Value) -> Value {
        match self {
            Self::Service(socket) => ask(socket, value),
            Self::Script(script) => Ask::of(&value)
                .expect("a tool's line")
                .answer(&|request| script.reply(request)),
        }
    }
}
type Answer = Box<dyn FnMut(&Value, usize) -> Value>;
/// A store that answers each request as it is told, and keeps what it was asked.
struct Script {
    count: usize,
    answer: RefCell<Answer>,
    requests: RefCell<Vec<Value>>,
}
impl Script {
    fn new(replies: Vec<Value>) -> Self {
        Self::with(replies.len(), move |_, index| replies[index].clone())
    }
    fn with(count: usize, answer: impl FnMut(&Value, usize) -> Value + 'static) -> Self {
        Self {
            count,
            answer: RefCell::new(Box::new(answer)),
            requests: RefCell::default(),
        }
    }
    fn reply(&self, request: &Request) -> Value {
        let request = serde_json::to_value(request).unwrap();
        let index = self.requests.borrow().len();
        assert!(index < self.count, "asked once too often: {request}");
        self.requests.borrow_mut().push(request.clone());
        (self.answer.borrow_mut())(&request, index)
    }
    fn actions(&self) -> Actions<'_> {
        Actions::Script(self)
    }
    /// Every request, in order: as many as the script has answers.
    fn finish(&self) -> Vec<Value> {
        let requests = self.requests.borrow().clone();
        assert_eq!(requests.len(), self.count, "{requests:?}");
        requests
    }
}
fn status() -> Value {
    json!({"ok":true,"store_id":STORE,"revision":0})
}
fn commit(id: u64) -> Value {
    json!({"ok":true,"store_id":STORE,"revision":1,"id":id,"delivery":1,
        "due_unix_ms":WALL+600_000,"local":pai_schedule::time::resolve(
            &pai_schedule::time::When::After{seconds:600}, &sample(0), "Etc/UTC").unwrap().local})
}
fn sample(ms: u64) -> ClockSample {
    ClockSample {
        unix_ms: WALL + ms as i64,
        boot_ms: ms,
        boot_id: "actions-fixture".into(),
        wall_trusted: true,
    }
}
#[derive(Clone)]
struct Injected(Arc<Mutex<ClockSample>>);
impl Clock for Injected {
    fn sample(&self) -> io::Result<ClockSample> {
        Ok(self.0.lock().unwrap().clone())
    }
}
struct Schedule {
    root: tempfile::TempDir,
    socket: PathBuf,
    clock: Injected,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<io::Result<()>>>,
}
impl Schedule {
    fn new() -> Self {
        let root = root();
        let socket = root.path().join("run/s");
        let clock = Injected(Arc::new(Mutex::new(sample(0))));
        let stop = Arc::new(AtomicBool::new(false));
        let config = Config {
            enabled: true,
            dir: root.path().join("data"),
            socket: socket.clone(),
            bus_root: root.path().join("b"),
            zone: "Etc/UTC".into(),
            utc_offset_minutes: None,
            run_for: None,
            report_every: pai_schedule::runtime::REPORT_EVERY,
            request_deadline: REAL_WAIT,
            topics_clock: None,
        };
        let worker = {
            let (clock, stop) = (clock.clone(), stop.clone());
            thread::spawn(move || pai_schedule::runtime::serve(config, clock, stop))
        };
        wait(|| UnixStream::connect(&socket).is_ok());
        Self {
            root,
            socket,
            clock,
            stop,
            worker: Some(worker),
        }
    }
}
impl Schedule {
    fn actions(&self) -> Actions<'static> {
        Actions::Service(self.socket.clone())
    }
}
impl Drop for Schedule {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap().unwrap();
        assert!(self.root.path().join("data/schedule.sqlite3").exists());
    }
}

#[test]
fn every_tool_changes_or_reads_the_real_store() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let names: Vec<_> = catalog().iter().map(|tool| tool.name).collect();
    let mut offered = NAMES.to_vec();
    offered.extend(["move_reminder", "change_timer", "skip_reminder"]);
    assert_eq!(names, offered);
    let timer = actions.call("set_timer", json!({"text":"Check the pasta","seconds":600}));
    assert_eq!(timer["result"]["status"], "committed");
    assert_eq!(timer["result"]["id"], 1);
    assert_eq!(timer["result"]["due_unix_ms"], WALL + 600_000);
    // The local HH:MM the model says, beside `local` (lamp-4ace, 25 Oct: it
    // read "07:34" out of `local` and said "seven thirty-four" at 21:07).
    let local = timer["result"]["local"].as_str().unwrap();
    assert_eq!(
        timer["result"]["clock"].as_str(),
        tools::clock_of(local).as_deref()
    );
    let once = actions.call("set_reminder", json!({"text":"Call Ana","time":"09:00","day":"tomorrow","zone":"Asia/Ho_Chi_Minh","fold":"reject"}));
    assert_eq!(once["result"]["id"], 2);
    for (args, id) in [
        (
            json!({"text":"Water plants","time":"10:00","every":"daily"}),
            3,
        ),
        (
            json!({"text":"Bins","time":"19:00","every":"weekly","weekday":"thursday","zone":"Etc/UTC"}),
            4,
        ),
    ] {
        assert_eq!(actions.call("repeat_reminder", args)["result"]["id"], id);
    }
    let list = actions.call("list_reminders", json!({}));
    assert_eq!(list["result"]["items"].as_array().unwrap().len(), 4);
    assert_eq!(list["result"]["complete"], true);
    assert_eq!(list["result"]["items"][2]["repeat"]["kind"], "daily");
    *schedule.clock.0.lock().unwrap() = sample(601_000);
    let snoozed = actions.call("snooze_reminder", json!({"id":1,"seconds":120}));
    assert_eq!(snoozed["result"]["status"], "committed");
    assert_eq!(snoozed["result"]["delivery"], 2);
    assert_eq!(snoozed["result"]["due_unix_ms"], WALL + 721_000);
    assert_eq!(
        actions.call("cancel_reminder", json!({"id":2}))["result"]["cancelled"],
        true
    );
    let item = ask(&schedule.socket, json!({"op":"get","id":1}));
    assert_eq!(item["item"]["delivery"], 2);
    assert_eq!(item["item"]["state"], "scheduled");
    let state = ask(&schedule.socket, json!({"op":"status"}));
    assert_eq!(state["items"], 3);
    assert_eq!(state["last_receipt"]["op"], "cancel");
}

#[test]
fn published_catalog_routes_relative_reminders_to_elapsed_timers() {
    let offered = json!({"tools": catalog()});
    let description = |name| {
        offered["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap()["description"]
            .as_str()
            .unwrap()
    };
    let timer = description("set_timer");
    // Another end is `change_timer`'s, which sets the new one first: told to cancel before it sets, the talk could lose both.
    assert!(!timer.contains("cancel"), "{timer}");
    for guidance in ["a reminder from now", "in two hours", "never choose one"] {
        assert!(
            timer.contains(guidance),
            "missing timer guidance: {guidance}"
        );
    }
    let reminder = description("set_reminder");
    for guidance in ["at a clock time", "never choose one"] {
        assert!(
            reminder.contains(guidance),
            "missing clock-time guidance: {guidance}"
        );
    }
}

#[test]
fn private_timer_receipts_connect_both_ids_and_keep_list_order() {
    let schedule = Schedule::new();
    let a = schedule.actions();
    let mine = |name: &str, args: Value| a.call_as(name, args, caller(Some(ANN), false));
    let set_tea = |act: &str| {
        a.raw(json!({
            "op":"call","name":"set_timer","args":{"text":"Tea","seconds":300},
            "id":act,"cause":"l-tea","caller":caller(Some(ANN),false)
        }))
    };
    let set = set_tea("a-tea");
    let first = &set["result"]["now"];
    assert_eq!(set["result"]["effect"], "changed", "{set}");
    assert_eq!(set["result"]["was"], "none");
    assert_eq!(set["result"]["thing"], r#"the timer "Tea" (id 1)"#);
    assert_eq!(first, "5 min, 5 min left, set 2026-10-14 08:00:00", "{set}");
    assert!(!set.to_string().contains(ANN));
    let duplicate = set_tea("a-tea-retry");
    assert_eq!(duplicate["result"]["effect"], "already");
    assert_eq!(duplicate["result"]["was"], *first);
    assert_eq!(duplicate["result"]["now"], *first);
    mine("set_reminder", json!({"text":"Bins","time":"20:00"}));
    *schedule.clock.0.lock().unwrap() = sample(60_000);
    let changed = mine("change_timer", json!({"id":1,"left_seconds":480}));
    let new = &changed["result"]["now"];
    let was = changed["result"]["was"].as_str().unwrap();
    assert!(
        was.contains("(id 1)") && was.contains("5 min, 4 min left"),
        "{changed}"
    );
    assert_eq!(changed["result"]["thing"], r#"the timer "Tea" (id 3)"#);
    assert_eq!(
        new, "8 min, 8 min left, first set 2026-10-14 08:00:00, changed 2026-10-14 08:01:00",
        "{changed}"
    );
    let list = mine("list_reminders", json!({}));
    assert_eq!(texts(&list), ["Bins", "Tea"]);
    assert!(list["result"].get("effect").is_none());
    let listed = &list["result"]["items"][1];
    assert_eq!(listed["seconds"], 480);
    assert_eq!(listed["set_unix_ms"], WALL + 60_000);
    assert_eq!(listed["first_set_unix_ms"], WALL);
    assert_eq!(listed["due_unix_ms"], WALL + 540_000);
    let bo = a.call_as("cancel_reminder", json!({"id":3}), caller(Some(BO), false));
    assert!(!bo.to_string().contains("Tea"));
    assert!(bo["result"].get("was").is_none());
    let no_match = mine("cancel_reminder", json!({"text":"coffee"}));
    assert_eq!(no_match["result"]["effect"], "nothing", "{no_match}");
    assert!(no_match["result"]["was"].is_null());
    let cancel = mine("cancel_reminder", json!({"id":3}));
    assert_eq!(cancel["result"]["was"], *new);
    assert_eq!(cancel["result"]["now"], "cancelled");
    assert_eq!(texts(&mine("list_reminders", json!({}))), ["Bins"]);
}

#[test]
fn private_timer_receipt_without_a_wall_clock_knows_the_duration_only() {
    let schedule = Schedule::new();
    schedule.clock.0.lock().unwrap().wall_trusted = false;
    let a = schedule.actions();
    let set = a.call("set_timer", json!({"text":"Toast","seconds":120}));
    let receipt = &set["result"]["now"];
    assert_eq!(receipt, "2 min, 2 min left", "{set}");
    assert_eq!(set["result"][tools::TELL_THEM], tools::NO_CLOCK);
    let two = a.call("set_timer", json!({"text":"Toast","seconds":60}));
    let next = two["result"][tools::TELL_THEM].as_str().unwrap();
    assert!(next.contains(tools::NO_CLOCK), "{two}");
    let before = &two["result"][tools::STILL_RUNNING][0];
    assert!(
        before["id"].is_u64() && before["rings_at"].is_null(),
        "{two}"
    );
    let list = a.call("list_reminders", json!({}));
    assert!(list["result"]["items"][0].get("set_unix_ms").is_none());
}

#[test]
fn private_series_receipts_describe_which_day_changed() {
    let schedule = Schedule::new();
    let a = schedule.actions();
    let set = a.call(
        "repeat_reminder",
        json!({"text":"Water","time":"10:00","every":"daily"}),
    );
    let skip = a.call("skip_reminder", json!({"id":1,"day":"today"}));
    assert_eq!(skip["result"]["was"], set["result"]["now"]);
    let now = skip["result"]["now"].as_str().unwrap();
    assert!(
        now.contains("skipping 2026-10-14") && now.contains("daily at 10:00"),
        "{skip}"
    );
    let again = a.call("skip_reminder", json!({"id":1,"day":"today"}));
    assert_eq!(again["result"]["effect"], "nothing");
    assert_eq!(again["result"]["now"], skip["result"]["now"]);
    let back = a.call(
        "skip_reminder",
        json!({"id":1,"day":"today","restore":true}),
    );
    assert_eq!(back["result"]["was"], skip["result"]["now"]);
    assert_eq!(back["result"]["now"], set["result"]["now"]);
}

#[test]
fn skip_one_series_by_text_or_id_and_show_whats_left_out() {
    let schedule = Schedule::new();
    let a = schedule.actions();
    for text in ["Drink water", "Vitamins"] {
        a.call(
            "repeat_reminder",
            json!({"text":text,"time":"10:00","every":"daily"}),
        );
    }
    a.call("set_timer", json!({"text":"Tea","seconds":180}));
    let before = a.call("list_reminders", json!({}));
    let skipped = a.call("skip_reminder", json!({"text":"water","day":"today"}));
    assert_eq!(skipped["result"]["status"], "committed", "{skipped}");
    assert_eq!(skipped["result"]["id"], 1);
    assert_eq!(skipped["result"]["due_unix_ms"], WALL + 26 * 3600000);
    let skipped = a.call(
        "skip_reminder",
        json!({"id":1,"day":"friday","through":"sunday"}),
    );
    assert_eq!(skipped["result"]["status"], "committed", "{skipped}");
    let after = a.call("list_reminders", json!({}));
    let items = &after["result"]["items"];
    assert_eq!(items[0]["id"], 1);
    assert_eq!(items[0]["repeat"]["kind"], "daily");
    assert_eq!(
        items[0]["skipped"],
        json!([{"from":"2026-10-14","through":"2026-10-14"},{"from":"2026-10-16","through":"2026-10-18"}])
    );
    assert_eq!(items[0]["due_unix_ms"], WALL + 26 * 3600000);
    assert_eq!(items[1], before["result"]["items"][1]);
    assert_eq!(items[2], before["result"]["items"][2]);
    for args in [
        json!({"id":3,"day":"next"}),
        json!({"id":2,"day":"yesterday"}),
        json!({"id":2,"day":"today","time":"12:00"}),
        json!({"id":2,"day":"tomorrow","through":"9999-12-31"}),
        json!({"id":2,"day":"tomorrow","through":"today"}),
        json!({"id":2,"text":"Water","day":"next"}),
    ] {
        let refused = a.call("skip_reminder", args);
        assert_ne!(refused["result"]["status"], "committed", "{refused}");
    }
    assert_eq!(a.call("list_reminders", json!({})), after);
}

#[test]
fn skip_requires_one_visible_series_and_a_move_cannot_drop_a_skip() {
    let schedule = Schedule::new();
    let a = schedule.actions();
    let ann = caller(Some(ANN), false);
    let bo = caller(Some(BO), false);
    for text in ["Drink water", "Water plants"] {
        let set = a.call_as(
            "repeat_reminder",
            json!({"text":text,"time":"10:00","every":"daily"}),
            ann.clone(),
        );
        assert_eq!(set["ok"], true, "{set}");
    }
    let before = a.app("list_reminders", json!({}));
    let ambiguous = a.call_as(
        "skip_reminder",
        json!({"text":"water","day":"today"}),
        ann.clone(),
    );
    assert_eq!(ambiguous["result"]["skipped"], false, "{ambiguous}");
    let hidden = a.call_as("skip_reminder", json!({"id":1,"day":"next"}), bo);
    assert_eq!(hidden["ok"], false, "{hidden}");
    assert_eq!(a.app("list_reminders", json!({})), before);
    let saved = a.call_as(
        "skip_reminder",
        json!({"id":1,"day":"tomorrow"}),
        ann.clone(),
    );
    assert_eq!(saved["result"]["status"], "committed", "{saved}");
    let moved = a.call_as(
        "move_reminder",
        json!({"id":1,"day":"today","time":"11:00"}),
        ann,
    );
    assert_eq!(moved["result"]["moved"], false, "{moved}");
    let after = a.app("list_reminders", json!({}));
    assert_eq!(
        after["result"]["items"][0]["skipped"],
        saved["result"]["skipped"]
    );
    assert_eq!(after["result"]["items"][1], before["result"]["items"][1]);
}

#[test]
fn new_schemas_use_the_small_provider_vocabulary() {
    let tools = serde_json::to_value(catalog()).unwrap();
    let encoded = tools.to_string();
    assert!(!encoded.contains("additionalProperties"));
    assert!(!encoded.contains("maxLength"));
    assert_eq!(tools.as_array().unwrap().len(), 9);
    for tool in tools.as_array().unwrap() {
        assert_eq!(tool["parameters"]["type"], "object");
        assert!(tool["parameters"]["properties"].is_object());
    }
    assert_eq!(
        tools[3]["parameters"]["properties"]["after_id"]["type"],
        "integer"
    );
}

/// The same request can refer to a reminder the person set or a hint the lamp gives by itself.
#[test]
fn cancellation_is_for_the_persons_own_reminders() {
    let tools = serde_json::to_value(catalog()).unwrap();
    let cancel = &tools[4];
    assert_eq!(cancel["name"], "cancel_reminder");
    let said = cancel["description"].as_str().unwrap();
    assert!(said.contains("only when asked"));
    assert!(said.contains("skip_reminder"));
    assert!(!said.contains("stop reminding me to drink water"));
    assert!(!said.contains("wellbeing_nudges"));
    assert!(cancel["parameters"]["properties"]["text"].is_object());
    assert_eq!(cancel["parameters"]["required"], json!([]));
}

/// A cancel by text: the one item whose text holds the words is cancelled,
/// a whole repeating series with it (an `every` series resolves to the same
/// cancel by id, pai-schedule's own tests); two that do are named and
/// nothing is cancelled; none says none.
#[test]
fn cancel_by_text_cancels_the_one_match_and_names_several() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    for args in [
        json!({"text":"Drink water","time":"09:00","every":"daily"}),
        json!({"text":"Water plants","time":"10:00","every":"daily"}),
        json!({"text":"Bins","time":"19:00","every":"daily"}),
    ] {
        let set = actions.call("repeat_reminder", args.clone());
        assert_eq!(set["ok"], true, "{args}: {set}");
    }
    // Two hold "water": named, nothing cancelled.
    let two = actions.call("cancel_reminder", json!({"text":"water"}));
    assert_eq!(two["result"]["cancelled"], false, "{two}");
    assert_eq!(two["result"]["matches"].as_array().unwrap().len(), 2);
    assert_eq!(ask(&schedule.socket, json!({"op":"status"}))["items"], 3);
    // None hold "pasta": none, nothing cancelled.
    let none = actions.call("cancel_reminder", json!({"text":"pasta"}));
    assert_eq!(none["result"]["matches"], json!([]), "{none}");
    // "drink water", any case: the every series alone, whole.
    let one = actions.call("cancel_reminder", json!({"text":"  DRINK WATER "}));
    assert_eq!(one["result"]["cancelled"], true, "{one}");
    let left = actions.call("list_reminders", json!({}));
    let texts: Vec<&str> = left["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["Water plants", "Bins"]);
}

/// #8840: a reminder moved by voice keeps its words and how it repeats, and
/// only its time changes: "move my 4 PM go-home reminder to 4:30" is one
/// daily item at 16:30 after it, never both. Two that match are named and
/// nothing moves; none says none; a timer or an interval series is not
/// moved by clock and nothing changes.
#[test]
fn move_by_text_keeps_the_repeat_and_changes_only_the_time() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    for (name, args) in [
        (
            "repeat_reminder",
            json!({"text":"Go home","time":"16:00","every":"daily"}),
        ),
        (
            "repeat_reminder",
            json!({"text":"Bins out","time":"19:00","every":"weekly","weekday":"thursday"}),
        ),
        (
            "set_reminder",
            json!({"text":"Call Ana","time":"09:00","day":"tomorrow"}),
        ),
        (
            "set_reminder",
            json!({"text":"Call the bank","time":"10:00","day":"tomorrow"}),
        ),
        ("set_timer", json!({"text":"Pasta","seconds":600})),
    ] {
        assert_eq!(actions.call(name, args.clone())["ok"], true, "{args}");
    }
    let moved = actions.call("move_reminder", json!({"text":"go home","time":"16:30"}));
    assert_eq!(moved["ok"], true, "{moved}");
    assert_eq!(moved["result"]["moved"], true, "{moved}");
    assert_eq!(moved["result"]["text"], "Go home", "{moved}");
    assert_eq!(moved["result"]["clock"], "16:30", "{moved}");
    assert_eq!(moved["result"]["repeat"], "daily", "{moved}");
    let weekly = actions.call("move_reminder", json!({"text":"bins","time":"20:00"}));
    assert_eq!(weekly["result"]["moved"], true, "{weekly}");
    assert_eq!(weekly["result"]["repeat"], "weekly", "{weekly}");
    let list = actions.call("list_reminders", json!({}));
    let items = list["result"]["items"].as_array().unwrap().clone();
    let of = |text: &str| -> Vec<Value> {
        items
            .iter()
            .filter(|item| item["text"] == text)
            .cloned()
            .collect()
    };
    let home = of("Go home");
    assert_eq!(home.len(), 1, "never both: {list}");
    assert_eq!(home[0]["repeat"]["kind"], "daily", "{list}");
    assert_eq!(home[0]["repeat"]["time"], "16:30", "{list}");
    let bins = of("Bins out");
    assert_eq!(bins.len(), 1, "{list}");
    assert_eq!(bins[0]["repeat"]["weekday"], "thursday", "{list}");
    assert_eq!(bins[0]["repeat"]["time"], "20:00", "{list}");
    // Two hold "call": named, nothing moved.
    let two = actions.call("move_reminder", json!({"text":"call","time":"11:00"}));
    assert_eq!(two["result"]["moved"], false, "{two}");
    assert_eq!(
        two["result"]["matches"].as_array().unwrap().len(),
        2,
        "{two}"
    );
    // None hold "dentist": none, nothing moved.
    let none = actions.call("move_reminder", json!({"text":"dentist","time":"11:00"}));
    assert_eq!(none["result"]["matches"], json!([]), "{none}");
    // A one-time reminder moves to its new time, still once.
    let ana = actions.call(
        "move_reminder",
        json!({"text":"ana","time":"09:15","day":"tomorrow"}),
    );
    assert_eq!(ana["result"]["moved"], true, "{ana}");
    assert_eq!(ana["result"]["repeat"], "once", "{ana}");
    // A timer is not moved by clock: nothing changes.
    let pasta = actions.call("move_reminder", json!({"text":"pasta","time":"12:00"}));
    assert_eq!(pasta["result"]["moved"], false, "{pasta}");
    let after = actions.call("list_reminders", json!({}));
    let texts: Vec<&str> = after["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts.len(), 5, "{after}");
    assert_eq!(texts.iter().filter(|t| **t == "Pasta").count(), 1);
    assert_eq!(texts.iter().filter(|t| **t == "Call Ana").count(), 1);
    assert_eq!(texts.iter().filter(|t| **t == "Call the bank").count(), 1);
}

#[test]
fn moving_a_wake_up_call_keeps_its_purpose() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let call = |name: &str, args: Value| actions.call_as(name, args, ann.clone());
    let set = call(
        "set_reminder",
        json!({"text":"Seven","wake":true,"time":"07:00","day":"tomorrow"}),
    );
    let moved = call(
        "move_reminder",
        json!({"id":set["result"]["id"],"time":"07:30"}),
    );
    assert_eq!(moved["result"]["moved"], true, "{set} {moved}");
    let list = call("list_reminders", json!({}));
    assert_eq!(list["result"]["items"][0]["wake"], true, "{list}");
}

/// "Two more minutes", "make it ten", "a minute less": the timer rings at its new end, once, with its words. By a minute more
/// after a minute it has just the length it was set with, and that is no second wish for the same.
#[test]
fn a_timer_that_runs_is_given_another_end() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let call = |name: &str, args: Value| actions.call_as(name, args, ann.clone());
    let set = call("set_timer", json!({"text":"Pasta","seconds":300}));
    let mom = call("set_reminder", json!({"text":"Call Mom","time":"09:00"}));
    *schedule.clock.0.lock().unwrap() = sample(60_000);
    let mut id = set["result"]["id"].clone();
    for (how, due_ms, told) in [
        (json!({"more_seconds": 60}), 360_000, "1 minute longer"),
        (json!({"more_seconds": -120}), 240_000, "2 minutes shorter"),
        (json!({"left_seconds": 600}), 660_000, "how long it runs"),
    ] {
        let mut args = how.clone();
        args["id"] = id;
        let changed = call("change_timer", args);
        let result = &changed["result"];
        assert_eq!(result["changed"], true, "{how}: {changed}");
        assert_eq!(result["status"], "committed", "{changed}");
        assert_eq!(result["due_unix_ms"], WALL + due_ms, "{how}: {changed}");
        let message = result["message"].as_str().unwrap();
        assert!(message.contains(told), "{how}: {changed}");
        id = result["id"].clone();
        let list = call("list_reminders", json!({}));
        assert_eq!(list["result"]["items"][1]["first_set_unix_ms"], WALL);
        assert_eq!(list["result"]["items"][1]["set_clock"], "08:00");
        assert_eq!(texts(&list), ["Call Mom", "Pasta"], "never both: {list}");
    }
    // Less than nothing left, a reminder, and one that isn't there: told so, and nothing changes.
    for args in [
        json!({"id": id, "more_seconds": -3_600}),
        json!({"id": mom["result"]["id"], "more_seconds": 60}),
        json!({"id": 99, "more_seconds": 60}),
    ] {
        let told = call("change_timer", args);
        assert_eq!(told["result"]["changed"], false, "{told}");
        assert!(told["result"]["next"].is_string(), "{told}");
    }
    for wrong in [
        json!({"id": id}),
        json!({"id": id, "more_seconds": 60, "left_seconds": 60}),
        json!({"id": id, "more_seconds": 0}),
        json!({"id": id, "left_seconds": 0}),
    ] {
        assert_eq!(
            call("change_timer", wrong.clone())["code"],
            "bad_arguments",
            "{wrong}"
        );
    }
    let list = call("list_reminders", json!({}));
    assert_eq!(list["result"]["items"][1]["due_unix_ms"], WALL + 660_000);
}

/// #8840, the Reviewer-lead's P2 on #8945: a one-time reminder set for
/// tomorrow and moved with no `day` ("move it to 10") stays tomorrow, in its
/// own zone, never today's.
#[test]
fn a_one_time_reminder_moved_with_no_day_stays_on_its_date() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let set = actions.call(
        "set_reminder",
        json!({"text":"Call Mom","time":"09:00","day":"tomorrow","zone":"Asia/Ho_Chi_Minh"}),
    );
    let before = set["result"]["local"].as_str().unwrap().to_owned();
    let moved = actions.call("move_reminder", json!({"text":"mom","time":"10:00"}));
    assert_eq!(moved["result"]["moved"], true, "{moved}");
    assert_eq!(moved["result"]["clock"], "10:00", "{moved}");
    let after = moved["result"]["local"].as_str().unwrap();
    assert_eq!(
        after[..10],
        before[..10],
        "the same date: {before} then {after}"
    );
    assert!(
        after.ends_with("[Asia/Ho_Chi_Minh]"),
        "its own zone: {after}"
    );
}

/// Set for after midnight and moved to this evening, it needs its day said: without one it stays on its
/// date and comes a day late (the virtual lamp, 26 Dec). So the tool asks for the day: while it could be
/// left out, the talk's model gave it in 0 of 20 such moves; asked for, in 19 of 20.
#[test]
fn one_set_for_after_midnight_is_moved_to_this_evening_by_its_day() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let date = |told: &Value| told["result"]["local"].as_str().unwrap()[..10].to_owned();
    let zone = "Asia/Ho_Chi_Minh";
    let today = date(&actions.call(
        "set_reminder",
        json!({"text":"Lock up","time":"23:00","day":"today","zone":zone}),
    ));
    let set = actions.call(
        "set_reminder",
        json!({"text":"Drink water","time":"00:28","zone":zone}),
    );
    assert_ne!(date(&set), today, "{set}");
    let stays = actions.call(
        "move_reminder",
        json!({"text":"drink water","time":"23:29"}),
    );
    assert_eq!(date(&stays), date(&set), "no day: its own date, {stays}");
    let comes = actions.call(
        "move_reminder",
        json!({"text":"drink water","time":"23:29","day":"today"}),
    );
    assert_eq!(date(&comes), today, "{comes}");
    let told = catalog()
        .into_iter()
        .find(|tool| tool.name == "move_reminder")
        .and_then(|tool| tool.parameters)
        .unwrap();
    assert_eq!(told["required"], json!(["time", "day"]));
    // For one that repeats the day changes nothing.
    actions.call(
        "repeat_reminder",
        json!({"text":"Plants","time":"08:00","every":"daily","zone":zone}),
    );
    let daily = actions.call(
        "move_reminder",
        json!({"text":"plants","time":"07:30","day":"today"}),
    );
    assert_eq!(daily["result"]["moved"], true, "{daily}");
    assert_eq!(daily["result"]["repeat"], "daily", "{daily}");
    assert_eq!(daily["result"]["clock"], "07:30", "{daily}");
}

/// #8840: a weekly reminder moved by its id keeps its weekday and its zone.
#[test]
fn a_weekly_reminder_moved_by_id_keeps_its_weekday_and_zone() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let set = actions.call(
        "repeat_reminder",
        json!({"text":"Bins out","time":"19:00","every":"weekly","weekday":"thursday","zone":"Asia/Ho_Chi_Minh"}),
    );
    let id = set["result"]["id"].as_u64().unwrap();
    let moved = actions.call("move_reminder", json!({"id":id,"time":"20:30"}));
    assert_eq!(moved["result"]["moved"], true, "{moved}");
    assert_eq!(moved["result"]["old_id"], id, "{moved}");
    let list = actions.call("list_reminders", json!({}));
    let items = list["result"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{list}");
    let repeat = &items[0]["repeat"];
    assert_eq!(
        (
            &repeat["kind"],
            &repeat["weekday"],
            &repeat["time"],
            &repeat["zone"]
        ),
        (
            &json!("weekly"),
            &json!("thursday"),
            &json!("20:30"),
            &json!("Asia/Ho_Chi_Minh")
        ),
        "{list}"
    );
}

/// #8840, the Reviewer-lead's P3 1 on #8945: the room's reminder (set by no
/// one), moved by Bo's line, is still the room's: Ann's line still hears of
/// it. Bo's own, moved by Bo, is still Bo's alone.
#[test]
fn a_room_reminder_moved_by_a_person_stays_the_rooms() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let room = json!({"asker":{"person":null,"owner":false},"setter":null});
    for (text, who) in [
        ("Water plants", &room),
        ("Bo's call", &caller(Some(BO), false)),
    ] {
        let set = actions.call_as(
            "repeat_reminder",
            json!({"text":text,"time":"10:00","every":"daily"}),
            who.clone(),
        );
        assert_eq!(set["ok"], true, "{set}");
    }
    for text in ["water", "bo's call"] {
        let moved = actions.call_as(
            "move_reminder",
            json!({"text":text,"time":"11:00"}),
            caller(Some(BO), false),
        );
        assert_eq!(moved["result"]["moved"], true, "{text}: {moved}");
    }
    let ann = actions.call_as("list_reminders", json!({}), caller(Some(ANN), false));
    assert_eq!(texts(&ann), ["Water plants"], "Ann hears the room's: {ann}");
    let bo = actions.call_as("list_reminders", json!({}), caller(Some(BO), false));
    let mut both = texts(&bo);
    both.sort();
    assert_eq!(both, ["Bo's call", "Water plants"], "{bo}");
}

/// #8840, the first builder's P2 on #8945: the set goes through and the
/// cancel of the old one then fails. The move is told as not done, with both
/// ids and what to say, never as moved; both stay set.
#[test]
fn a_move_whose_cancel_fails_says_both_are_set() {
    let schedule = Schedule::new();
    let real = schedule.socket.clone();
    let setup = schedule.actions();
    let set = setup.call(
        "repeat_reminder",
        json!({"text":"Go home","time":"16:00","every":"daily"}),
    );
    let old = set["result"]["id"].as_u64().unwrap();
    // Every request reaches the real Schedule but the cancel, refused as
    // busy: list_set to find it, list_set for what is set with the same words, as for
    // any line that sees everyone's, and set, then status and the cancel.
    let script = Script::with(5, move |request, _| {
        if request["op"] == "cancel" {
            json!({"ok":false,"error":"busy"})
        } else {
            ask(&real, request.clone())
        }
    });
    let moved = script
        .actions()
        .app("move_reminder", json!({"text":"go home","time":"16:30"}));
    let ops: Vec<Value> = script.finish().iter().map(|r| r["op"].clone()).collect();
    assert_eq!(
        ops,
        ["list_set", "list_set", "set", "status", "cancel"],
        "{moved}"
    );
    let result = &moved["result"];
    assert_eq!(moved["ok"], true, "{moved}");
    assert_eq!(result["moved"], false, "{moved}");
    assert_eq!(result["old_kept"], true, "{moved}");
    assert_eq!(result["old_id"], old, "{moved}");
    assert!(
        result["id"].as_u64().is_some_and(|new| new != old),
        "{moved}"
    );
    assert!(
        result["next"].as_str().unwrap().contains("old_id"),
        "{moved}"
    );
    let list = setup.call("list_reminders", json!({}));
    assert_eq!(texts(&list), ["Go home", "Go home"], "both stay: {list}");
}

/// "Set a tea timer.", "Remind me to call my mum.": the call may come without a length or a time, so
/// none is made up, and what comes back says to ask for it.
#[test]
fn a_timer_without_a_length_or_a_reminder_without_a_time_is_not_set_and_asks_for_it() {
    let script = Script::new(vec![]);
    let actions = script.actions();
    for (name, code, ask) in [
        ("set_timer", "no_length", "for how long"),
        ("set_reminder", "no_time", "what time"),
    ] {
        let reply = actions.call(name, json!({"text": "tea"}));
        assert_eq!(
            (&reply["ok"], &reply["code"]),
            (&json!(false), &json!(code))
        );
        let told = reply["error"].as_str().unwrap();
        assert!(told.contains("is set") && told.contains(ask), "{told}");
    }
}

#[test]
fn invalid_text_says_why_before_a_set_reaches_the_store() {
    let script = Script::new(vec![]);
    let actions = script.actions();
    for (text, reason) in [
        ("   ".to_owned(), "blank"),
        ("private\ntext".to_owned(), "control character"),
        (format!("{}!", "茶".repeat(100)), "300 UTF-8 bytes"),
    ] {
        for (name, args) in [
            ("set_timer", json!({"text":text,"seconds":1})),
            ("set_reminder", json!({"text":text,"time":"08:30"})),
            (
                "repeat_reminder",
                json!({"text":text,"time":"08:30","every":"daily"}),
            ),
        ] {
            let reply = actions.app(name, args.clone());
            assert_eq!(reply["code"], "bad_text", "{reply}");
            assert!(reply["error"].as_str().unwrap().contains(reason), "{reply}");
            assert!(!reply["error"].as_str().unwrap().contains(&text));
            assert_eq!(tools::asked(name, &args).unwrap_err(), reply);
        }
    }
    assert!(script.finish().is_empty());
}

/// As they say it: "on Friday at noon", and "make it Monday". A day that can't be read is told as that, with what a day may
/// be: the talk's model had asked for the same eight times (30 Dec).
#[test]
fn a_reminder_is_set_for_a_weekday_and_moved_to_one() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let due = |told: &Value| told["result"]["local"].as_str().unwrap()[..16].to_owned();
    // It is Wednesday, 14 October.
    let set = actions.call(
        "set_reminder",
        json!({"text":"Buy flowers","time":"12:00","day":"friday"}),
    );
    assert_eq!(due(&set), "2026-10-16T12:00", "{set}");
    let moved = actions.call(
        "move_reminder",
        json!({"text":"buy flowers","time":"10:00","day":"monday"}),
    );
    assert_eq!(due(&moved), "2026-10-19T10:00", "{moved}");
    for (name, day) in [
        ("set_reminder", "2026-02-29"),
        ("set_reminder", "in three days"),
        ("move_reminder", "someday"),
    ] {
        let args = json!({"text":"Buy flowers","time":"12:00","day":day});
        let told = actions.app(name, args);
        assert_eq!(told["code"], "bad_day", "{day}: {told}");
        let why = told["error"].as_str().unwrap();
        assert!(why.contains("a weekday as in friday"), "{why}");
    }
    let list = actions.call("list_reminders", json!({}));
    assert_eq!(texts(&list), ["Buy flowers"], "{list}");
}

/// "Move it to Friday" of one that comes every Monday: it comes on Fridays then, and is told so. One that comes every day has
/// no weekday, and nobody hears that it was moved.
#[test]
fn a_weekly_reminder_moved_to_a_weekday_comes_on_that_one() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let due = |told: &Value| told["result"]["local"].as_str().unwrap()[..16].to_owned();
    // It is Wednesday, 14 October.
    let set = json!({"text":"Bins","time":"09:00","every":"weekly","weekday":"monday"});
    let set = actions.call("repeat_reminder", set);
    assert_eq!(due(&set), "2026-10-19T09:00", "{set}");
    // Without a weekday in it, a move changes the time alone.
    for (day, time, comes) in [
        ("friday", "10:00", "2026-10-16T10:00"),
        ("next", "11:00", "2026-10-16T11:00"),
    ] {
        let moved = actions.call(
            "move_reminder",
            json!({"text":"bins","time":time,"day":day}),
        );
        assert_eq!(moved["result"]["moved"], true, "{day}: {moved}");
        assert_eq!(moved["result"]["weekday"], "friday", "{day}: {moved}");
        assert_eq!(due(&moved), comes, "{day}: {moved}");
    }
    let list = actions.call("list_reminders", json!({}));
    assert_eq!(texts(&list), ["Bins"], "{list}");
    assert_eq!(list["result"]["items"][0]["repeat"]["weekday"], "friday");

    let daily = json!({"text":"Water","time":"09:00","every":"daily"});
    let daily = actions.call("repeat_reminder", daily);
    let told = actions.call(
        "move_reminder",
        json!({"text":"water","time":"10:00","day":"friday"}),
    );
    assert_eq!(told["result"]["moved"], false, "{told}");
    let next = told["result"]["next"].as_str().unwrap();
    assert!(next.contains("comes every day"), "{next}");
    let list = actions.call("list_reminders", json!({}));
    let ids: Vec<_> = (list["result"]["items"].as_array().unwrap().iter())
        .map(|item| item["id"].clone())
        .collect();
    assert!(ids.contains(&daily["result"]["id"]), "{list}");
}

#[test]
fn malformed_arguments_and_unknown_fields_never_reach_the_store() {
    let script = Script::new(vec![]);
    let actions = script.actions();
    let cases = [
        ("set_timer", json!({"text":"x","seconds":0})),
        ("set_timer", json!({"text":"x","seconds":31_536_001})),
        ("set_timer", json!({"text":"x","seconds":1.5})),
        ("set_timer", json!({"text":"x","seconds":-1})),
        ("set_timer", json!({"text":"x","seconds":1,"guard":{}})),
        ("set_reminder", json!({"text":"x","time":"24:00"})),
        ("set_reminder", json!({"text":"x","time":"9:00"})),
        ("set_reminder", json!({"text":"x","time":"12:60"})),
        (
            "set_reminder",
            json!({"text":"x","time":"12:00","zone":"+07:00"}),
        ),
        (
            "set_reminder",
            json!({"text":"x","time":"12:00","fold":"first"}),
        ),
        (
            "repeat_reminder",
            json!({"text":"x","time":"12:00","every":"weekly"}),
        ),
        (
            "repeat_reminder",
            json!({"text":"x","time":"12:00","every":"daily","weekday":"monday"}),
        ),
        (
            "repeat_reminder",
            json!({"text":"x","time":"12:00","every":"monthly"}),
        ),
        ("list_reminders", json!({"after_id":-1})),
        ("list_reminders", json!({"pending_only":"yes"})),
        ("list_reminders", json!({"limit":1000})),
        ("list_reminders", json!({"pending_only":null})),
        (
            "set_reminder",
            json!({"text":"x","time":"12:00","zone":null}),
        ),
        (
            "repeat_reminder",
            json!({"text":"x","time":"12:00","every":"daily","weekday":null}),
        ),
        ("list_reminders", Value::Null),
        ("cancel_reminder", json!({"id":0})),
        ("cancel_reminder", json!({"id":1,"delivery":1})),
        // Neither or both of id and text, or an empty text.
        ("cancel_reminder", json!({})),
        ("cancel_reminder", json!({"id":1,"text":"water"})),
        ("cancel_reminder", json!({"text":"  "})),
        ("snooze_reminder", json!({"id":1,"seconds":0})),
        ("snooze_reminder", json!({"id":1,"seconds":1,"delivery":1})),
    ];
    for (name, args) in cases {
        assert_eq!(
            actions.app(name, args.clone())["code"],
            "bad_arguments",
            "{name}: {args}"
        );
    }
    assert_eq!(
        actions.raw(
            json!({"op":"call","name":"set_timer","args":{"text":"x","seconds":1},"guard":{}})
        )["code"],
        "bad_arguments"
    );
    script.finish();
}

#[test]
fn lost_commit_reply_is_unknown_and_never_retried_with_another_guard() {
    let script = Script::new(vec![status(), Value::Null]);
    let actions = script.actions();
    let reply = actions.call("set_timer", json!({"text":"private label","seconds":600}));
    assert_eq!(reply["code"], "uncertain");
    assert!(
        reply["error"]
            .as_str()
            .unwrap()
            .contains("may have happened")
    );
    assert!(!reply.to_string().contains("private label"));
    let requests = script.finish();
    assert_eq!(requests.len(), 2);
    // A line's set reads its own list first (29e7: the same timer twice).
    assert_eq!(requests[0]["op"], "list_set");
    assert_eq!(requests[1]["op"], "set");
    assert_eq!(requests[1]["guard"]["revision"], 0);
    assert_eq!(
        requests[1]["guard"]["request_id"].as_str().unwrap().len(),
        32
    );
}

#[test]
fn definite_conflicts_are_not_retried_and_storage_failures_stay_uncertain() {
    for (code, expected) in [
        ("conflict", "conflict"),
        ("storage", "uncertain"),
        ("uncertain", "uncertain"),
        ("timeout", "uncertain"),
        ("mystery", "uncertain"),
        ("full", "full"),
        ("bad_time", "bad_time"),
        ("not_found", "not_found"),
        ("busy", "unavailable"),
    ] {
        let script = Script::new(vec![
            status(),
            json!({"ok":false,"error":code,"message":"arbitrary private service text"}),
        ]);
        let got = script
            .actions()
            .app("set_timer", json!({"text":"x","seconds":1}));
        assert_eq!(got["code"], expected, "{code}");
        assert!(!got.to_string().contains("arbitrary private"));
        assert_eq!(script.finish().len(), 2);
    }
}

#[test]
fn incorrect_success_identity_revision_or_deadline_never_becomes_confirmation() {
    let mut malformed = vec![json!({"ok":true}), commit(0)];
    for (key, value) in [
        ("store_id", json!("f".repeat(32))),
        ("revision", json!(2)),
        ("delivery", json!(2)),
        ("local", json!("next week")),
        ("due_unix_ms", json!(-1)),
    ] {
        let mut reply = commit(1);
        reply[key] = value;
        malformed.push(reply);
    }
    for reply in malformed {
        let script = Script::new(vec![status(), reply]);
        assert_eq!(
            script
                .actions()
                .app("set_timer", json!({"text":"x","seconds":600}))["code"],
            "uncertain"
        );
        script.finish();
    }
}

fn listed(id: u64, text: String) -> Value {
    let c = commit(id);
    json!({"id":id,"delivery":1,"text":text,"kind":"reminder","state":"scheduled","due_unix_ms":c["due_unix_ms"],"local":c["local"],"repeat":null,"snoozed":false,"late":false})
}

#[test]
fn listing_keeps_complete_escaped_labels_and_returns_the_actual_remaining_cursor() {
    let text = "\\\"".repeat(150);
    assert_eq!(text.len(), 300);
    let items: Vec<_> = (1..=8).map(|id| listed(id, text.clone())).collect();
    let script = Script::with(2, move |request, index| {
        assert_eq!(request["op"], "list_set");
        let after = request["after_id"].as_u64().unwrap();
        if index == 0 {
            assert_eq!(after, 0);
        } else {
            assert!(after > 0 && after < 8);
        }
        json!({"ok":true,"store_id":STORE,"revision":8,"items":items.iter().filter(|v|v["id"].as_u64().unwrap()>after).cloned().collect::<Vec<_>>(),"next_after_id":null})
    });
    let actions = script.actions();
    let first = actions.call("list_reminders", json!({}));
    let result = &first["result"];
    assert!(result.to_string().len() <= MAX_RESULT_BYTES);
    assert_eq!(result["complete"], false);
    let included = result["items"].as_array().unwrap();
    assert!(included.len() < 8 && !included.is_empty());
    assert!(included.iter().all(|v| v["text"] == text));
    assert_eq!(result["next_after_id"], included.last().unwrap()["id"]);
    let second = actions.call(
        "list_reminders",
        json!({"after_id":result["next_after_id"]}),
    );
    assert!(second["result"].to_string().len() <= MAX_RESULT_BYTES);
    assert!(
        second["result"]["items"][0]["id"].as_u64().unwrap()
            > result["next_after_id"].as_u64().unwrap()
    );
    script.finish();
}

#[test]
fn empty_filtered_list_and_service_pagination_remain_explicit() {
    for (items, next, pending, complete) in [
        (json!([]), Value::Null, true, true),
        (json!([listed(3, "x".into())]), json!(3), false, false),
    ] {
        let script = Script::new(vec![
            json!({"ok":true,"store_id":STORE,"revision":1,"items":items,"next_after_id":next}),
        ]);
        let got = script.actions().call(
            "list_reminders",
            json!({"pending_only":pending,"after_id":2}),
        );
        assert_eq!(got["result"]["complete"], complete);
        assert_eq!(got["result"]["pending_only"], pending);
        script.finish();
    }
}

#[test]
fn malformed_lists_and_snooze_nonpending_state_never_make_a_mutation() {
    for response in [
        json!({"items":[listed(2,"x".into()),listed(1,"x".into())],"next_after_id":null}),
        json!({"items":[listed(1,"x".into())],"next_after_id":2}),
        json!({"items":[],"next_after_id":1}),
    ] {
        let mut reply = status();
        reply
            .as_object_mut()
            .unwrap()
            .extend(response.as_object().unwrap().clone());
        let script = Script::new(vec![reply]);
        assert_eq!(
            script.actions().app("list_reminders", json!({}))["code"],
            "unavailable"
        );
        script.finish();
    }
    let mut reply = status();
    reply["item"] = listed(1, "x".into());
    let script = Script::new(vec![reply]);
    assert_eq!(
        script
            .actions()
            .app("snooze_reminder", json!({"id":1,"seconds":10}))["code"],
        "not_pending"
    );
    assert_eq!(script.finish().len(), 1);
}

#[derive(Clone, Default)]
struct FaultDisk(Arc<Mutex<FaultState>>);
#[derive(Default)]
struct FaultState {
    bytes: Option<Vec<u8>>,
    fail: bool,
    after_commit: bool,
}
impl pai_schedule::engine::Persistence for FaultDisk {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().bytes.clone())
    }
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        if !state.fail || state.after_commit {
            state.bytes = Some(bytes.to_vec());
        }
        if state.fail {
            Err(io::Error::other("authored commit fault"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn real_engine_failure_before_or_after_snapshot_commit_is_never_confirmed() {
    for after_commit in [false, true] {
        let disk = FaultDisk::default();
        let mut engine =
            pai_schedule::engine::Engine::open(disk.clone(), "Etc/UTC", &sample(0), STORE).unwrap();
        {
            let mut state = disk.0.lock().unwrap();
            state.fail = true;
            state.after_commit = after_commit;
        }
        let script = Script::with(2, move |request, _| {
            let request = serde_json::from_value(request.clone()).unwrap();
            match engine.answer(request, &sample(0)) {
                Ok(value) => value,
                Err(error) => pai_schedule::protocol::refusal(error.code, error.message),
            }
        });
        let actions = script.actions();
        let reply = actions.call("set_timer", json!({"text":"commit fault","seconds":30}));
        assert_eq!(reply["code"], "uncertain");
        assert_eq!(script.finish().len(), 2);
        let state: Value =
            serde_json::from_slice(disk.0.lock().unwrap().bytes.as_ref().unwrap()).unwrap();
        assert_eq!(
            state["items"].as_array().unwrap().len(),
            usize::from(after_commit)
        );
    }
}

#[test]
fn first_and_repeated_asks_to_durable_receipts_are_measured() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let mut durations = Vec::new();
    let mut failures = 0;
    for index in 0..21 {
        let started = Instant::now();
        let reply = actions.call(
            "set_timer",
            json!({"text":format!("host timing {index}"),"seconds":600}),
        );
        durations.push(started.elapsed().as_micros() as u64);
        if reply["result"]["status"] != "committed" {
            failures += 1;
        }
    }
    // Third's P3 on #1603: a list of what is due now also reads Status, so
    // it is timed too (within the same one deadline as every call).
    let mut due_lists = Vec::new();
    for _ in 0..10 {
        let started = Instant::now();
        let reply = actions.call("list_reminders", json!({"pending_only":true}));
        due_lists.push(started.elapsed().as_micros() as u64);
        if reply["result"]["not_yet_due"] != 21 {
            failures += 1;
        }
    }
    due_lists.sort_unstable();
    let first = durations.remove(0);
    durations.sort_unstable();
    let percentile = |p: usize| durations[(p * durations.len()).div_ceil(100) - 1];
    eprintln!(
        "schedule_tools_timing {}",
        json!({
            "boundary":"client entry before the socket connect to the parsed durable reply",
            "machine_os":std::env::consts::OS,"machine_arch":std::env::consts::ARCH,
            "fixture":"real Schedule service, private SQLite FULL store, injected clock; no provider or lamp",
            "first_us":first,"repeated_count":durations.len(),"total_count":21,"failures":failures,
            "repeated_p50_us":percentile(50),"repeated_p95_us":percentile(95),"repeated_max_us":durations.last().unwrap(),
            "target_us":250_000,"target_is_not_a_functional_assertion":true,
            "cold_scope":"first mutation after both newly started host services published readiness; process/store startup excluded",
            "pending_only_list_p50_us":due_lists[4],"pending_only_list_max_us":due_lists[9]
        })
    );
    assert_eq!(failures, 0);
}

/// #1595, lamp-4ace on 18 Oct at 19:40: "cancel my timer" 15 s after a
/// two-minute timer was set listed with `pending_only`, which holds only
/// items already due, so the list was empty, the model said nothing was
/// set, and the timer rang. A just-set timer is in the plain list; a list of
/// what is due says how many are set and not yet due, and tells the model
/// to list again; cancelled by its id, it is gone and never comes due.
#[test]
fn a_just_set_timer_is_listed_counted_beside_a_due_only_list_and_cancelled_for_good() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let timer = actions.call("set_timer", json!({"text":"Tea","seconds":120}));
    assert_eq!(timer["result"]["status"], "committed");
    let id = timer["result"]["id"].as_u64().unwrap();
    *schedule.clock.0.lock().unwrap() = sample(15_000);
    let all = actions.call("list_reminders", json!({}));
    assert_eq!(all["result"]["items"][0]["id"], id);
    assert!(all["result"].get("not_yet_due").is_none(), "{all}");
    let due = actions.call("list_reminders", json!({"pending_only":true}));
    assert_eq!(due["result"]["items"], json!([]), "{due}");
    assert_eq!(due["result"]["not_yet_due"], 1, "{due}");
    assert_eq!(due["result"]["next"], tools::NOT_YET_DUE);
    assert!(due["result"].to_string().len() <= MAX_RESULT_BYTES);
    assert_eq!(
        actions.call("cancel_reminder", json!({"id":id}))["result"]["cancelled"],
        true
    );
    // Past its time it is neither due nor set.
    *schedule.clock.0.lock().unwrap() = sample(130_000);
    wait(|| ask(&schedule.socket, json!({"op":"status"}))["items"] == 0);
    let after = actions.call("list_reminders", json!({"pending_only":true}));
    assert_eq!(after["result"]["items"], json!([]));
    assert!(after["result"].get("not_yet_due").is_none(), "{after}");
    // The schema says what pending_only means.
    let listing = catalog()
        .into_iter()
        .find(|f| f.name == "list_reminders")
        .unwrap();
    let said = serde_json::to_string(&listing.parameters).unwrap();
    assert!(said.contains("due and not said"), "{said}");
}

/// #1595, its last part (First, 11:39 on 19 Oct): each listed item says its
/// kind, so "cancel my timer" with a timer and a reminder both due picks the
/// timer and leaves the reminder. A snoozed timer is still a timer.
#[test]
fn cancel_my_timer_with_a_reminder_also_due_cancels_only_the_timer() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let timer = actions.call("set_timer", json!({"text":"Pasta","seconds":60}));
    let reminder = actions.call(
        "set_reminder",
        json!({"text":"Call the plumber","time":"08:02","day":"today","zone":"Etc/UTC"}),
    );
    let (timer, reminder) = (
        timer["result"]["id"].as_u64().unwrap(),
        reminder["result"]["id"].as_u64().unwrap(),
    );
    *schedule.clock.0.lock().unwrap() = sample(130_000);
    wait(|| ask(&schedule.socket, json!({"op":"status"}))["pending"] == 2);
    let due = actions.call("list_reminders", json!({"pending_only":true}));
    let kinds: Vec<_> = due["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["id"].as_u64().unwrap(), i["kind"].clone()))
        .collect();
    assert_eq!(
        kinds,
        [(timer, json!("timer")), (reminder, json!("reminder"))],
        "{due}"
    );
    // What the model does for "cancel my timer": the item whose kind is timer.
    let picked = kinds.iter().find(|(_, k)| k == "timer").unwrap().0;
    assert_eq!(
        actions.call("cancel_reminder", json!({"id":picked}))["result"]["cancelled"],
        true
    );
    let left = actions.call("list_reminders", json!({}));
    assert_eq!(
        left["result"]["items"].as_array().unwrap().len(),
        1,
        "{left}"
    );
    assert_eq!(left["result"]["items"][0]["id"], reminder);
    assert_eq!(left["result"]["items"][0]["kind"], "reminder");
    assert_eq!(left["result"]["items"][0]["state"], "pending");
    // A snoozed timer keeps its kind.
    let again = actions.call("set_timer", json!({"text":"Eggs","seconds":60}));
    let again = again["result"]["id"].as_u64().unwrap();
    *schedule.clock.0.lock().unwrap() = sample(200_000);
    wait(|| ask(&schedule.socket, json!({"op":"status"}))["pending"] == 2);
    let snoozed = actions.call("snooze_reminder", json!({"id":again,"seconds":60}));
    assert_eq!(snoozed["result"]["snoozed"], true, "{snoozed}");
    let all = actions.call("list_reminders", json!({}));
    let eggs = all["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == again)
        .unwrap();
    assert_eq!(eggs["kind"], "timer", "{all}");
}

/// The reviewer's P3 on #1603: a `pending_only` page kept full of long due
/// labels still has room for `not_yet_due` and its `next`, so a list of what
/// is due, with one more item set and not yet due, fits the provider's
/// allowance and says the count, instead of failing as uncertain.
#[test]
fn a_full_due_only_page_still_fits_its_count_of_what_is_not_yet_due() {
    // Labels of quotes (two bytes each once escaped) of every length from
    // 300 down to 150, so that some page lands just under the allowance
    // without the room kept for the count.
    for length in (150..=300).rev() {
        let text = "\"".repeat(length);
        let items: Vec<_> = (1..=8)
            .map(|id| {
                let mut item = listed(id, text.clone());
                item["state"] = json!("pending");
                item
            })
            .collect();
        let script = Script::with(2, move |request, index| match index {
            0 => {
                assert_eq!(request["op"], "list_set");
                assert_eq!(request["pending_only"], true);
                json!({"ok":true,"store_id":STORE,"revision":1,"items":items,"next_after_id":null})
            }
            _ => {
                assert_eq!(request["op"], "status");
                json!({"ok":true,"store_id":STORE,"revision":1,"items":9,"pending":8})
            }
        });
        let got = script
            .actions()
            .app("list_reminders", json!({"pending_only":true}));
        let result = &got["result"];
        assert!(
            result.to_string().len() <= MAX_RESULT_BYTES,
            "{length}: {}",
            result.to_string().len()
        );
        assert_eq!(result["not_yet_due"], 1, "{length}: {got}");
        assert_eq!(result["next"], tools::NOT_YET_DUE);
        // What did not fit is said by the cursor, never dropped.
        let shown = result["items"].as_array().unwrap().len() as u64;
        assert!(shown >= 1);
        if shown < 8 {
            assert_eq!(result["next_after_id"], shown, "{length}");
            assert_eq!(result["complete"], false);
        }
        script.finish();
    }
}

/// The clock the model says, from the schedule's `local`: the wall clock's
/// hour and minute, never the minute and second (lamp-4ace, 25 Oct).
#[test]
fn the_clock_is_the_local_hour_and_minute() {
    use tools::clock_of;
    assert_eq!(
        clock_of("2026-10-25T21:07:34.939+07:00[Asia/Ho_Chi_Minh]").as_deref(),
        Some("21:07")
    );
    assert_eq!(
        clock_of("2026-10-26T09:00:00+00:00[Etc/UTC]").as_deref(),
        Some("09:00")
    );
    assert_eq!(clock_of("next week"), None);
    assert_eq!(clock_of("2026-10-25T9:7"), None);
}

/// The person's call (30 Oct): asked when a reminder was set, the lamp says
/// it from the list. Each item set through the real service says its day
/// and local clock time; a day on it is `yesterday`.
#[test]
fn each_listed_item_says_when_it_was_set_and_a_day_on_it_is_yesterday() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    *schedule.clock.0.lock().unwrap() = sample(3_600_000);
    let set = actions.call(
        "set_reminder",
        json!({"text":"Call Ana","time":"18:00","day":"tomorrow"}),
    );
    assert_eq!(set["result"]["status"], "committed", "{set}");
    let today = actions.call("list_reminders", json!({}));
    let item = &today["result"]["items"][0];
    assert_eq!(
        (item["set_day"].as_str(), item["set_clock"].as_str()),
        (Some("today"), Some("09:00")),
        "{today}"
    );
    *schedule.clock.0.lock().unwrap() = sample(25 * 3_600_000);
    let next_day = actions.call("list_reminders", json!({}));
    let item = &next_day["result"]["items"][0];
    assert_eq!(
        (item["set_day"].as_str(), item["set_clock"].as_str()),
        (Some("yesterday"), Some("09:00")),
        "{next_day}"
    );
}

/// An older Schedule service's item has no set time, and one whose set time
/// is malformed is not told: both list with it null, never guessed, and
/// the rest of the item stands.
#[test]
fn an_item_without_a_readable_set_time_lists_with_it_unknown() {
    let mut odd = listed(2, "Bins".into());
    odd["set_local"] = json!("yesterday morning");
    odd["set_day"] = json!("yesterday");
    let mut good = listed(3, "Tea".into());
    good["set_local"] = json!("2026-10-13T21:05:00+07:00[Asia/Ho_Chi_Minh]");
    good["set_day"] = json!("2026-10-13");
    let script = Script::new(vec![json!({"ok":true,"store_id":STORE,"revision":3,
        "items":[listed(1, "Call Ana".into()), odd, good],"next_after_id":null})]);
    let got = script.actions().app("list_reminders", json!({}));
    let items = got["result"]["items"].as_array().unwrap();
    let said: Vec<_> = items
        .iter()
        .map(|i| {
            (
                i["text"].as_str().unwrap(),
                i["set_day"].clone(),
                i["set_clock"].clone(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("Call Ana", Value::Null, Value::Null),
            ("Bins", Value::Null, Value::Null),
            ("Tea", json!("2026-10-13"), json!("21:05")),
        ],
        "{got}"
    );
    script.finish();
}

/// `list_reminders`' description names any question about reminders as answered only after it, tells of those
/// already said, and never lists unasked (rule 8).
#[test]
fn list_reminders_is_described_for_questions_about_reminders() {
    let listing = catalog()
        .into_iter()
        .find(|f| f.name == "list_reminders")
        .unwrap();
    assert_eq!(listing.description, tools::LIST_DESCRIBED);
    for words in [
        "said in the last 7 days",
        "before you answer any question about them",
        "never unasked",
    ] {
        assert!(listing.description.contains(words), "{words}");
    }
    assert!(
        listing.description.len() <= 1_024,
        "{}",
        listing.description.len()
    );
}

const ANN: &str = "p-0123456789abcdef";
const BO: &str = "p-fedcba9876543210";

fn caller(person: Option<&str>, owner: bool) -> Value {
    json!({"asker":{"person":person,"owner":owner},"setter":person})
}
fn texts(list: &Value) -> Vec<String> {
    list["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{list}"))
        .iter()
        .map(|i| i["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The voice's private room (`PAI_PRIVATE_ROOM`, the owner's call on 6 Nov):
/// the line hears and changes every reminder, whoever set it, through the
/// real server. Here the caller names no setter, so the new reminder belongs to the room.
#[test]
fn a_private_room_line_hears_and_changes_every_reminder_through_the_real_server() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let everyone = json!({"everyone":true});
    let set = |text: &str, who: &Value| {
        let told = actions.call_as(
            "set_reminder",
            json!({"text":text,"time":"08:10"}),
            who.clone(),
        );
        assert_eq!(told["result"]["status"], "committed", "{told}");
        told["result"]["id"].as_u64().unwrap()
    };
    let pills = set("Ann's pills", &caller(Some(ANN), true));
    set("Bo's call", &caller(Some(BO), false));
    set("Water the plant", &everyone);
    let list = |who: &Value| actions.call_as("list_reminders", json!({}), who.clone());
    assert_eq!(
        texts(&list(&everyone)),
        ["Ann's pills", "Bo's call", "Water the plant"]
    );
    // What it set is the room's, so a line that isn't in the room hears it too.
    assert_eq!(
        texts(&list(&caller(Some(BO), false))),
        ["Bo's call", "Water the plant"]
    );
    let cancelled = actions.call_as("cancel_reminder", json!({"id":pills}), everyone.clone());
    assert_eq!(cancelled["ok"], true, "{cancelled}");
    assert_eq!(texts(&list(&everyone)), ["Bo's call", "Water the plant"]);
}

/// Bo can correct Ann's time in a private room. Once the room stops sharing,
/// the item must still be Ann's, even when the correcting line was anonymous.
#[test]
fn a_private_room_correction_keeps_the_original_setter() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let bo = caller(Some(BO), false);
    let mut shared = bo.clone();
    shared["everyone"] = json!(true);
    let set = actions.call_as(
        "set_timer",
        json!({"text":"Pasta","seconds":120}),
        ann.clone(),
    );
    let id = &set["result"]["id"];
    let change = json!({"id":id,"left_seconds":300});
    let refused = actions.call_as("change_timer", change.clone(), bo.clone());
    assert_eq!(refused["result"]["changed"], false, "{refused}");
    let changed = actions.call_as("change_timer", change, shared.clone());
    assert_eq!(changed["result"]["changed"], true, "{changed}");
    let set = actions.call_as(
        "set_reminder",
        json!({"text":"Bins","time":"11:00"}),
        ann.clone(),
    );
    assert_eq!(set["ok"], true, "{set}");
    let moved = actions.app("move_reminder", json!({"text":"Bins","time":"12:00"}));
    assert_eq!(moved["result"]["moved"], true, "{moved}");

    let list = |who| actions.call_as("list_reminders", json!({}), who);
    let both = list(shared);
    assert_eq!(texts(&both), ["Pasta", "Bins"]);
    for item in both["result"]["items"].as_array().unwrap() {
        assert_eq!(item["set_by"], "someone else", "{item}");
    }
    for reply in [changed, moved, both] {
        assert!(!reply.to_string().contains(ANN));
        assert!(!reply.to_string().contains(BO));
    }
    assert_eq!(texts(&list(ann)), ["Pasta", "Bins"]);
    assert!(texts(&list(bo)).is_empty());
    assert!(texts(&list(caller(None, false))).is_empty());
}

/// In a private room a reminder is still kept as its setter's (contract 0.189), and every line
/// hears it. Another with the same words is set and says the first is there, for the model to judge.
#[test]
fn a_private_room_line_that_names_its_setter_keeps_whose_it_is() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = json!({"asker":{"person":ANN,"owner":false},"setter":ANN,"everyone":true});
    let nobody = json!({"asker":{"person":null,"owner":false},"setter":null,"everyone":true});
    let set = |who: &Value| {
        let args = json!({"text":"Pasta","seconds":600});
        actions.call_as("set_timer", args, who.clone())
    };
    let first = set(&ann);
    assert_eq!(first["result"]["status"], "committed", "{first}");
    let list = |who: &Value| actions.call_as("list_reminders", json!({}), who.clone());
    let bo = json!({"asker":{"person":BO},"everyone":true});
    for (who, by) in [
        (&ann, "the person asking"),
        (&bo, "someone else"),
        (&nobody, "a known person"),
    ] {
        let reply = list(who);
        assert_eq!(texts(&reply), ["Pasta"]);
        assert_eq!(reply["result"]["items"][0]["set_by"], by);
        assert!(!reply.to_string().contains(ANN));
        assert!(!reply.to_string().contains(BO));
    }
    assert_eq!(texts(&list(&caller(Some(ANN), false))), ["Pasta"]);
    // Outside the private room it is hers alone.
    assert!(texts(&list(&caller(Some(BO), false))).is_empty());
    let another = set(&nobody);
    assert_eq!(another["result"]["status"], "committed", "{another}");
    assert_eq!(
        another["result"][tools::STILL_RUNNING][0]["id"],
        first["result"]["id"]
    );
}

/// Reviewer-three's after-merge P2 on #4527, the first builder's (a): two
/// people each asking "my reminders" hear their own; a guest's cancel or
/// snooze by the owner's id is refused as not found; a call without its
/// caller is nobody's. One set with nobody sure is the room's (option 1 on
/// #4656's after-merge P2 for timers, the first builder on #4710, 3 Nov
/// 10:09, for every item): every line, an unknown face too, hears it and may
/// cancel it, short or long.
#[test]
fn each_person_hears_and_changes_only_their_own_and_the_rooms_reminders_through_the_real_server() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let owner = caller(Some(ANN), true);
    let bo = caller(Some(BO), false);
    let unknown = caller(None, false);
    // Reminders, due at 08:10, 600 s after `WALL`: one set by nobody is
    // every line's.
    let set = |text: &str, who: &Value| {
        let told = actions.call_as(
            "set_reminder",
            json!({"text":text,"time":"08:10"}),
            who.clone(),
        );
        assert_eq!(told["result"]["status"], "committed", "{told}");
        told["result"]["id"].as_u64().unwrap()
    };
    let pills = set("Ann's pills", &owner);
    set("Bo's call", &bo);
    let plant = set("Water the plant", &unknown);
    let list = |who: &Value| actions.call_as("list_reminders", json!({}), who.clone());
    assert_eq!(texts(&list(&owner)), ["Ann's pills", "Water the plant"]);
    assert_eq!(texts(&list(&bo)), ["Bo's call", "Water the plant"]);
    assert_eq!(texts(&list(&unknown)), ["Water the plant"]);
    // Not due yet, the line's own count: Bo is told of his and the room's.
    let due = actions.call_as("list_reminders", json!({"pending_only":true}), bo.clone());
    assert_eq!(due["result"]["not_yet_due"], 2, "{due}");
    // A call without its caller is nobody's: it hears only the room's.
    let bare = actions.raw(json!({"op":"call","name":"list_reminders","args":{}}));
    assert_eq!(texts(&bare), ["Water the plant"]);
    for (id, who) in [(pills, &bo), (pills, &unknown)] {
        let refused = actions.call_as("cancel_reminder", json!({"id":id}), who.clone());
        assert_eq!(refused["code"], "not_found", "{refused}");
    }
    *schedule.clock.0.lock().unwrap() = sample(601_000);
    let refused = actions.call_as(
        "snooze_reminder",
        json!({"id":pills,"seconds":60}),
        bo.clone(),
    );
    assert_eq!(refused["code"], "not_found", "{refused}");
    // The app's view, the owner's, is every item.
    assert_eq!(
        texts(&json!({"result":actions.app("list_reminders", json!({}))["result"]})),
        ["Ann's pills", "Bo's call", "Water the plant"]
    );
    let snoozed = actions.call_as(
        "snooze_reminder",
        json!({"id":pills,"seconds":60}),
        owner.clone(),
    );
    assert_eq!(snoozed["result"]["status"], "committed", "{snoozed}");
    // The room's reminder: anyone in the room may stop it, Bo too.
    let cancelled = actions.call_as("cancel_reminder", json!({"id":plant}), bo.clone());
    assert_eq!(cancelled["result"]["cancelled"], true, "{cancelled}");
    assert_eq!(texts(&list(&owner)), ["Ann's pills"]);
    // At the stove, no face seen: the timer it sets it hears and cancels,
    // and the relative reminder three weeks out it set too.
    let pasta = actions.call_as(
        "set_timer",
        json!({"text":"Pasta","seconds":600}),
        unknown.clone(),
    );
    let pasta = pasta["result"]["id"].as_u64().unwrap();
    let weeks = actions.call_as(
        "set_timer",
        json!({"text":"Renew the visa","seconds":21 * 86_400}),
        unknown.clone(),
    );
    assert_eq!(weeks["result"]["status"], "committed", "{weeks}");
    assert_eq!(texts(&list(&unknown)), ["Pasta", "Renew the visa"]);
    let cancelled = actions.call_as("cancel_reminder", json!({"id":pasta}), unknown.clone());
    assert_eq!(cancelled["result"]["cancelled"], true, "{cancelled}");
    assert_eq!(texts(&list(&unknown)), ["Renew the visa"]);
    assert_eq!(texts(&list(&bo)), ["Bo's call", "Renew the visa"]);
}

/// The mind's ask says its id, its cause and its claim (Brain v3's contract):
/// a timer is set as without them, and any other key is still refused.
#[test]
fn a_timer_asked_with_its_id_cause_and_claim_is_set() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ask = json!({"op":"call","name":"set_timer","args":{"text":"Stretch","seconds":60},
        "id":"d-1-a1","cause":"l-70","claim":{"source":"pai-mind","priority":"person",
        "clock_id":"boot-1","until_us":11_000_000}});
    let set = actions.raw(ask.clone());
    assert_eq!(set["result"]["status"], "committed", "{set}");
    let mut more = ask;
    more["guard"] = json!({});
    assert_eq!(actions.raw(more)["code"], "bad_arguments");
}

/// "Forget everything about me": the voice's own op cancels every reminder
/// the person set, and nobody else's. A model can't name it: it is no tool.
#[test]
fn a_persons_forget_cancels_their_reminders_only_through_the_voices_own_op() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    for (text, who) in [("Ann's pills", ANN), ("Ann's call", ANN), ("Bo's call", BO)] {
        let told = actions.call_as(
            "set_timer",
            json!({"text":text,"seconds":600}),
            caller(Some(who), false),
        );
        assert_eq!(told["result"]["status"], "committed", "{told}");
    }
    let forgot = actions.raw(json!({"op":"schedule_forget","person":ANN}));
    assert_eq!(forgot["result"]["forgotten"], 2, "{forgot}");
    assert_eq!(
        texts(&json!({"result":actions.app("list_reminders", json!({}))["result"]})),
        ["Bo's call"]
    );
    let refused = actions.raw(json!({"op":"schedule_forget","person":"Ann"}));
    assert_eq!(refused["code"], "bad_arguments", "{refused}");
    let model = actions.call_as(
        "schedule_forget",
        json!({"person":BO}),
        caller(Some(BO), false),
    );
    assert_ne!(model["ok"], true, "{model}");
    assert_eq!(
        texts(&json!({"result":actions.app("list_reminders", json!({}))["result"]})),
        ["Bo's call"]
    );
}

/// Each pending item acknowledged on the Schedule socket, as the voice's
/// consumer does once one is said.
fn ack_pending(schedule: &Schedule) {
    let page = ask(
        &schedule.socket,
        json!({"op":"list","after_id":0,"limit":8,"pending_only":true}),
    );
    for item in page["items"].as_array().unwrap() {
        let status = ask(&schedule.socket, json!({"op":"status"}));
        let acked = ask(
            &schedule.socket,
            json!({"op":"ack","guard":{"store_id":status["store_id"],"revision":status["revision"],
                "request_id":format!("ack-{}", item["id"])},"id":item["id"],"delivery":item["delivery"]}),
        );
        assert_eq!(acked["acknowledged"], true, "{acked}");
    }
}

/// 29e7, 2 Nov: reminders said late were gone from the list, and "what
/// reminders did I set earlier?" was answered "I don't see either still
/// set". They are now listed as said, to their own line only, waiting for
/// an answer until one comes.
#[test]
fn a_reminder_said_late_is_listed_as_said_to_its_own_line_only() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let bo = caller(Some(BO), false);
    for text in ["Send the report", "Buy the gift"] {
        let told = actions.call_as(
            "set_reminder",
            json!({"text":text,"time":"08:10"}),
            ann.clone(),
        );
        assert_eq!(told["result"]["status"], "committed", "{told}");
    }
    // An hour on, the microphones open and both are said, 50 minutes
    // late.
    *schedule.clock.0.lock().unwrap() = sample(3_600_000);
    thread::sleep(Duration::from_millis(1_200));
    ack_pending(&schedule);
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert!(texts(&list).is_empty(), "{list}");
    let said = list["result"]["said_recently"].as_array().unwrap();
    let said_texts: Vec<_> = said.iter().map(|s| s["text"].as_str().unwrap()).collect();
    assert_eq!(said_texts, ["Buy the gift", "Send the report"], "{list}");
    assert_eq!(said[0]["waiting_for_answer"], true);
    assert_eq!(said[0]["said_clock"], "09:00");
    assert_eq!(said[0]["said_day"], "today");
    assert_eq!(said[0]["due_clock"], "08:10");
    assert_eq!(list["result"]["said_complete"], true);
    // Bo hears none of them.
    let theirs = actions.call_as("list_reminders", json!({}), bo.clone());
    assert_eq!(theirs["result"]["said_recently"], json!([]), "{theirs}");
    // An answer on a line: noticed, and still listed as said.
    let noticed = ask(&schedule.socket, json!({"op":"noticed"}));
    assert_eq!(noticed["noticed"], 2, "{noticed}");
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert_eq!(
        list["result"]["said_recently"][0]["waiting_for_answer"],
        false
    );
    // A forget takes Ann's said ones with her reminders.
    let forgot = actions.raw(json!({"op":"schedule_forget","person":ANN}));
    assert_eq!(forgot["ok"], true, "{forgot}");
    let list = actions.call_as("list_reminders", json!({}), ann);
    assert_eq!(list["result"]["said_recently"], json!([]), "{list}");
}

#[test]
fn a_repeat_delivery_and_another_egg_timer_are_different_requests() {
    let (mut retries, mut seconds) = (0, 0);
    for (i, ms) in [0, 1, 350, 900, 1_000, 2_900, 9_999, 29_000, 65_000, 120_000]
        .into_iter()
        .enumerate()
    {
        let schedule = Schedule::new();
        let actions = schedule.actions();
        let ask = |act: &str, line: &str| {
            actions.raw(json!({
                "op":"call", "name":"set_timer", "id":format!("a-{i}-{act}"),
                "cause":format!("line-{i}-{line}"),"caller":caller(Some(ANN),false),
                "args":{"text":"Egg","seconds":300}
            }))
        };
        let first = ask("first", "one");
        assert_eq!(first["result"]["status"], "committed", "{first}");
        *schedule.clock.0.lock().unwrap() = sample(ms);
        let retry = ask("retry", "one");
        let second = ask("another", "two");
        let list = actions.call_as("list_reminders", json!({}), caller(Some(ANN), false));
        retries += usize::from(
            retry["result"]["status"] == "already_set"
                && retry["result"]["id"] == first["result"]["id"],
        );
        seconds += usize::from(
            second["result"]["status"] == "committed"
                && second["result"]["id"] != first["result"]["id"]
                && texts(&list).len() == 2,
        );
    }
    assert_eq!((retries, seconds), (10, 10));
}

/// Asked for by its length, a timer's answer says how long it runs, and how to say a time only where one was asked for.
#[test]
fn a_timer_is_told_by_its_length_and_a_reminder_by_its_time() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    for (seconds, length) in [
        (1, "1 second"),
        (20, "20 seconds"),
        (90, "1 minute 30 seconds"),
        (600, "10 minutes"),
        (5_400, "1 hour 30 minutes"),
        (129_600, "1 day 12 hours"),
    ] {
        let set = actions.call("set_timer", json!({"text":length,"seconds":seconds}));
        assert_eq!(set["result"]["runs_for"], length, "{set}");
        assert!(set["result"].get("say").is_none(), "{set}");
        // For the programs that go by it.
        assert!(set["result"]["clock"].is_string(), "{set}");
    }
    let set = actions.call("set_reminder", json!({"text":"Call Ana","time":"09:00"}));
    assert_eq!(set["result"]["say"], tools::SAY_CLOCK, "{set}");
    assert!(set["result"].get("runs_for").is_none(), "{set}");
}

/// Retrying an act for a line reuses its timer. The line may have
/// another length in it, and another person may ask the same thing.
#[test]
fn a_timer_retry_is_scoped_to_its_line_and_what_that_line_asked_for() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let ask = |act: &str, text: &str, seconds: u64| {
        actions.raw(json!({
            "op":"call","name":"set_timer","cause":"l-1","caller":ann,"id":act,
            "args":{"text":text,"seconds":seconds}
        }))
    };
    let first = ask("a-1", "Drink water", 300);
    assert_eq!(first["result"]["status"], "committed", "{first}");
    *schedule.clock.0.lock().unwrap() = sample(181_000);
    let again = ask("a-2", "drink    water", 300);
    assert_eq!(again["result"]["status"], "already_set", "{again}");
    assert_eq!(again["result"]["id"], first["result"]["id"]);
    assert_eq!(again["result"]["clock"], first["result"]["clock"]);
    assert_eq!(again["result"]["runs_for"], "5 minutes");
    assert_eq!(
        texts(&actions.call_as("list_reminders", json!({}), ann.clone())).len(),
        1
    );
    // Bo's is his own.
    let bo = actions.call_as(
        "set_timer",
        json!({"text":"Drink water","seconds":300}),
        caller(Some(BO), false),
    );
    assert_eq!(bo["result"]["status"], "committed", "{bo}");
    // Another length in the same line: they want both, and nothing is told as left over.
    let other = ask("a-3", "Drink water", 120);
    assert_eq!(other["result"]["status"], "committed", "{other}");
    for none in [tools::STILL_RUNNING, tools::TELL_THEM] {
        assert!(other["result"][none].is_null(), "{other}");
    }
    // From another line it is told, each with what runs from before.
    let later_line = |line: &str, seconds: u64| {
        let set = actions.raw(json!({
            "op":"call","name":"set_timer","cause":line,"caller":ann,"id":line,
            "args":{"text":"Eggs","seconds":seconds}
        }));
        set["result"].clone()
    };
    let eggs = later_line("l-2", 300);
    assert!(eggs[tools::TELL_THEM].is_null(), "{eggs}");
    let two = later_line("l-3", 60);
    assert_eq!(two[tools::STILL_RUNNING][0]["id"], eggs["id"], "{two}");
    assert_eq!(
        two[tools::TELL_THEM],
        "They have two timers \"Eggs\" now: this one, and the one from before still runs. Tell them that, and ask \
         whether the one from before should go."
    );
    assert!(two["message"].is_null(), "not only saved: {two}");
    let three = later_line("l-4", 30);
    let told = three[tools::TELL_THEM].as_str().unwrap();
    assert!(told.starts_with("They have 3 timers"), "{told}");
    // No cause means there is no evidence of a retry.
    let later = actions.call_as(
        "set_timer",
        json!({"text":"Drink water","seconds":300}),
        ann,
    );
    assert_eq!(later["result"]["status"], "committed", "{later}");
}

/// A reminder by a time is known again as a timer is. Another line's is its own, as is another time.
#[test]
fn a_reminder_asked_twice_in_one_line_is_set_once() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let ask = |line: &str, act: &str, time: &str| {
        actions.raw(json!({
            "op":"call","name":"set_reminder","cause":line,"caller":ann,"id":act,
            "args":{"text":"Call Ana","time":time}
        }))
    };
    let first = ask("l-1", "a-1", "09:00");
    assert_eq!(first["result"]["status"], "committed", "{first}");
    let again = ask("l-1", "a-2", "09:00");
    assert_eq!(again["result"]["status"], "already_set", "{again}");
    assert_eq!(again["result"]["id"], first["result"]["id"]);
    assert_eq!(again["result"]["clock"], first["result"]["clock"]);
    assert_eq!(again["result"]["say"], tools::SAY_CLOCK);
    for (line, act, time) in [("l-1", "a-3", "10:00"), ("l-2", "a-4", "09:00")] {
        let other = ask(line, act, time);
        assert_eq!(other["result"]["status"], "committed", "{other}");
    }
}

#[test]
fn a_retried_timer_can_be_beyond_the_first_page() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    for n in 0..8 {
        let set = actions.call(
            "set_timer",
            json!({"text":format!("tea {n}"),"seconds":600}),
        );
        assert_eq!(set["result"]["status"], "committed", "{set}");
    }
    let ask = |id: &str| {
        actions.raw(json!({
            "op":"call","id":id,"cause":"@".repeat(64),"name":"set_timer",
            "args":{"text":"Egg","seconds":300}
        }))
    };
    let first = ask("a-9");
    let again = ask("a-10");
    assert_eq!(first["result"]["id"], 9, "{first}");
    assert_eq!(again["result"]["status"], "already_set", "{again}");
    assert_eq!(again["result"]["id"], first["result"]["id"]);
}

/// The memory owner's option 2 (4 Nov, 29e7: "what reminders do I have?"
/// read as the room's, told "only call your dad", the person's own left
/// out): the room's list says how many belong to someone, a count only,
/// never their text, time or whose, the empty list too; a person's line
/// is told none.
#[test]
fn the_rooms_list_tells_only_how_many_belong_to_someone() {
    let schedule = Schedule::new();
    let on = schedule.actions();
    let ann = caller(Some(ANN), false);
    let room = caller(None, false);
    let mom = on.call_as(
        "set_reminder",
        json!({"text":"Call your mom","time":"08:10"}),
        ann.clone(),
    );
    assert_eq!(mom["result"]["status"], "committed", "{mom}");
    // The room's line, the store holding only the person's own: none of
    // the room's, never told as none set.
    let empty = on.call_as("list_reminders", json!({}), room.clone());
    assert_eq!(texts(&empty), Vec::<String>::new());
    assert_eq!(empty["result"]["hidden"], 1, "{empty}");
    let dad = on.call_as(
        "set_reminder",
        json!({"text":"Call your dad","time":"08:20"}),
        room.clone(),
    );
    assert_eq!(dad["result"]["status"], "committed", "{dad}");
    let told = on.call_as("list_reminders", json!({}), room.clone());
    assert_eq!(texts(&told), ["Call your dad"]);
    assert_eq!(told["result"]["hidden"], 1, "{told}");
    assert_eq!(told["result"]["hidden_note"], HIDDEN);
    let text = told.to_string();
    for owned in ["mom", ANN, "08:10"] {
        assert!(!text.contains(owned), "{owned} in {text}");
    }
    // The person's own line hears theirs and is told of none hidden.
    let theirs = on.call_as("list_reminders", json!({}), ann.clone());
    assert_eq!(texts(&theirs), ["Call your mom", "Call your dad"]);
    assert!(theirs["result"].get("hidden").is_none(), "{theirs}");
    assert!(theirs["result"].get("hidden_note").is_none(), "{theirs}");
}

// C68, lamp-06c1 on 11 Nov at 01:30 (stock 11450): "Call the plumber." was
// said, "snooze it" came 9 s later, only list_reminders ran, and the lamp
// said "Snoozing it for five minutes. Nothing is due right now, so there's
// nothing to snooze."; the cancel after it found it "already gone". A
// one-time reminder just said may be snoozed or cancelled by its own line
// while the minds still remember the announcement.

/// Ann's "Call the plumber" set for 08:15, said at 08:15:01: its id, as
/// `list_reminders` names it among those just said.
fn said_plumber(schedule: &Schedule, actions: &Actions) -> u64 {
    let ann = caller(Some(ANN), false);
    let set = actions.call_as(
        "set_reminder",
        json!({"text":"Call the plumber","time":"08:15"}),
        ann.clone(),
    );
    assert_eq!(set["result"]["status"], "committed", "{set}");
    *schedule.clock.0.lock().unwrap() = sample(901_000);
    thread::sleep(Duration::from_millis(1_200));
    ack_pending(schedule);
    *schedule.clock.0.lock().unwrap() = sample(910_000);
    let list = actions.call_as("list_reminders", json!({}), ann);
    assert!(texts(&list).is_empty(), "{list}");
    let said = &list["result"]["said_recently"][0];
    assert_eq!(said["text"], "Call the plumber", "{list}");
    assert_eq!(list["result"]["said_note"], tools::JUST_SAID, "{list}");
    said["id"]
        .as_u64()
        .unwrap_or_else(|| panic!("no id: {list}"))
}

#[test]
fn a_reminder_just_said_is_snoozed_and_set_again_n_minutes_later() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let id = said_plumber(&schedule, &actions);
    let snoozed = actions.call_as(
        "snooze_reminder",
        json!({"id":id,"seconds":600}),
        ann.clone(),
    );
    assert_eq!(snoozed["result"]["status"], "committed", "{snoozed}");
    assert_eq!(snoozed["result"]["snoozed"], true);
    assert!(
        snoozed["result"]["thing"]
            .as_str()
            .unwrap()
            .contains("Call the plumber")
    );
    assert!(snoozed["result"]["was"].as_str().unwrap().contains("due"));
    assert!(
        snoozed["result"]["now"]
            .as_str()
            .unwrap()
            .contains("snoozed, 10 min left")
    );
    assert_eq!(snoozed["result"]["again_in"], "10 minutes");
    assert!(snoozed["result"].get("say").is_none(), "{snoozed}");
    assert_eq!(snoozed["result"]["clock"], "08:25");
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert_eq!(texts(&list), ["Call the plumber"], "{list}");
    assert_eq!(list["result"]["items"][0]["snoozed"], true);
    assert_eq!(list["result"]["items"][0]["clock"], "08:25");
    // Said once more when due again.
    *schedule.clock.0.lock().unwrap() = sample(1_510_000);
    thread::sleep(Duration::from_millis(1_200));
    let due = actions.call_as("list_reminders", json!({"pending_only":true}), ann);
    assert_eq!(texts(&due), ["Call the plumber"], "{due}");
}

#[test]
fn a_reminder_just_said_is_cancelled_for_good_by_id_or_by_its_words() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let id = said_plumber(&schedule, &actions);
    let cancelled = actions.call_as("cancel_reminder", json!({"id":id}), ann.clone());
    assert_eq!(cancelled["result"]["cancelled"], true, "{cancelled}");
    // Ended: a snooze after it changes nothing, and says so.
    let snoozed = actions.call_as(
        "snooze_reminder",
        json!({"id":id,"seconds":300}),
        ann.clone(),
    );
    assert_eq!(snoozed["code"], "said_too_long_ago", "{snoozed}");
    *schedule.clock.0.lock().unwrap() = sample(1_300_000);
    thread::sleep(Duration::from_millis(1_200));
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert!(texts(&list).is_empty(), "{list}");
    // By its words, as "cancel the plumber one" is asked.
    let schedule = Schedule::new();
    let actions = schedule.actions();
    said_plumber(&schedule, &actions);
    let cancelled = actions.call_as("cancel_reminder", json!({"text":"plumber"}), ann);
    assert_eq!(cancelled["result"]["cancelled"], true, "{cancelled}");
}

#[test]
fn a_snooze_after_the_window_does_nothing_and_says_so() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    let id = said_plumber(&schedule, &actions);
    // Exactly ten minutes after the announcement.
    *schedule.clock.0.lock().unwrap() = sample(1_501_000);
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert!(
        list["result"]["said_recently"][0].get("id").is_none(),
        "{list}"
    );
    assert!(list["result"].get("said_note").is_none(), "{list}");
    for (name, args) in [
        ("snooze_reminder", json!({"id":id,"seconds":300})),
        ("cancel_reminder", json!({"id":id})),
    ] {
        let told = actions.call_as(name, args, ann.clone());
        assert_eq!(told["ok"], false, "{told}");
        assert_eq!(told["code"], "said_too_long_ago", "{told}");
        assert!(
            told["error"]
                .as_str()
                .unwrap()
                .contains("never that it is snoozed"),
            "{told}"
        );
    }
    let list = actions.call_as("list_reminders", json!({}), ann);
    assert!(texts(&list).is_empty(), "{list}");
}

#[test]
fn another_persons_line_never_snoozes_or_cancels_a_reminder_just_said() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let id = said_plumber(&schedule, &actions);
    // The conversation went on for three minutes. Only Ann gets the id.
    *schedule.clock.0.lock().unwrap() = sample(1_081_000);
    let list = actions.call_as("list_reminders", json!({}), caller(Some(ANN), false));
    assert_eq!(list["result"]["said_recently"][0]["id"], id, "{list}");
    for other in [caller(Some(BO), false), caller(None, false)] {
        let list = actions.call_as("list_reminders", json!({}), other.clone());
        assert_eq!(list["result"]["said_recently"], json!([]), "{list}");
        for (name, args) in [
            ("snooze_reminder", json!({"id":id,"seconds":300})),
            ("cancel_reminder", json!({"id":id})),
        ] {
            let told = actions.call_as(name, args, other.clone());
            assert_eq!(told["code"], "not_found", "{told}");
        }
    }
    // Still Ann's to snooze.
    let snoozed = actions.call_as(
        "snooze_reminder",
        json!({"id":id,"seconds":300}),
        caller(Some(ANN), false),
    );
    assert_eq!(snoozed["result"]["status"], "committed", "{snoozed}");
}

/// The 01:30 sequence replayed: set fourteen minutes ahead (req 128),
/// listed (129), said (130), "snooze it" 9 s later (131), listed (132),
/// then cancelled (133).
#[test]
fn the_0130_plumber_sequence_snoozes_then_cancels() {
    let schedule = Schedule::new();
    let actions = schedule.actions();
    let ann = caller(Some(ANN), false);
    *schedule.clock.0.lock().unwrap() = sample(60_000);
    let set = actions.call_as(
        "set_reminder",
        json!({"text":"Call the plumber","time":"08:15"}),
        ann.clone(),
    );
    assert_eq!(set["result"]["clock"], "08:15", "{set}");
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert_eq!(texts(&list), ["Call the plumber"]);
    *schedule.clock.0.lock().unwrap() = sample(901_000);
    thread::sleep(Duration::from_millis(1_200));
    ack_pending(&schedule);
    // 9 s on: the model lists, finds it just said, and snoozes it.
    *schedule.clock.0.lock().unwrap() = sample(910_000);
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert!(texts(&list).is_empty(), "{list}");
    let id = list["result"]["said_recently"][0]["id"].as_u64().unwrap();
    let snoozed = actions.call_as(
        "snooze_reminder",
        json!({"id":id,"seconds":tools::SNOOZE_DEFAULT_SECONDS}),
        ann.clone(),
    );
    assert_eq!(snoozed["result"]["status"], "committed", "{snoozed}");
    assert_eq!(snoozed["result"]["clock"], "08:20");
    let list = actions.call_as("list_reminders", json!({}), ann.clone());
    assert_eq!(texts(&list), ["Call the plumber"], "{list}");
    let cancelled = actions.call_as("cancel_reminder", json!({"text":"plumber"}), ann.clone());
    assert_eq!(cancelled["result"]["cancelled"], true, "{cancelled}");
    *schedule.clock.0.lock().unwrap() = sample(1_210_000);
    thread::sleep(Duration::from_millis(1_200));
    let list = actions.call_as("list_reminders", json!({}), ann);
    assert!(texts(&list).is_empty(), "{list}");
}

#[path = "tools_fixture.rs"]
mod tools_fixture;
