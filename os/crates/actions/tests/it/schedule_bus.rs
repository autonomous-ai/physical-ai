//! The reminder tools on Schedule's bus service (`schedule/call`, #10152):
//! the adapter asks the bus and never its socket, an absent Schedule is
//! `unavailable`, and a change whose answer is lost is `uncertain` and never
//! asked again. Schedule is a stand-in on a test bus, each side named in the
//! kernel's place; the real service's answers on the bus are pinned in
//! pai-schedule's own tests.
use super::*;
use pai_bus::{
    Bus,
    service::{Caller, Calls, Server, Writer},
};

/// The stand-in's caller as the kernel would name pai-actions.
const ACTIONS: &[Writer] = &[Writer::new("pai-actions.service", "root")];
/// The stand-in as the kernel would name pai-schedule, run as root here:
/// a test has no `pai` user.
const SCHEDULE: &[Writer] = &[Writer::new("pai-schedule.service", "root")];

fn named(unit: &str) -> Caller {
    Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(unit.into()),
    }
}

/// A stand-in Schedule on its bus service, answering `count` calls with
/// `answer` (a null answer is none at all), and what it was asked.
struct OnBus {
    root: tempfile::TempDir,
    requests: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl OnBus {
    /// The bus, with nobody serving `schedule/call` on it.
    fn nobody() -> Self {
        Self {
            root: root(),
            requests: Arc::default(),
            stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    fn with(count: usize, mut answer: impl FnMut(&Value, usize) -> Value + Send + 'static) -> Self {
        let mut on_bus = Self::nobody();
        let bus = on_bus.bus();
        let mut server = Server::bind_private_for_test(
            &bus,
            client::SERVICE,
            client::TYPE,
            "schedule",
            ACTIONS,
            named("pai-actions.service"),
        )
        .unwrap();
        let captured = on_bus.requests.clone();
        let stop = on_bus.stop.clone();
        on_bus.worker = Some(thread::spawn(move || {
            let mut index = 0;
            while index < count && !stop.load(Ordering::Acquire) {
                let Some(request) = server.recv(Duration::from_millis(20)).unwrap() else {
                    continue;
                };
                captured.lock().unwrap().push(request.body.clone());
                let reply = answer(&request.body, index);
                if !reply.is_null() {
                    server.reply(request, Ok(reply)).unwrap();
                }
                index += 1;
            }
        }));
        on_bus
    }

    fn bus(&self) -> Bus {
        Bus::new(self.root.path().join("b")).unwrap()
    }

    /// An adapter whose socket is never there: only the bus can answer it.
    fn adapter(&self) -> Adapter {
        let calls = Calls::new_private_from_naming(
            &self.bus(),
            client::SERVICE,
            client::TYPE,
            "actions",
            SCHEDULE,
            Arc::new(|| Box::new(|_| Some(named("pai-schedule.service")))),
        );
        Adapter::new(self.root.path().join("no-socket"))
            .unwrap()
            .on_bus_calls(calls)
    }

    fn finish(&mut self) -> Vec<Value> {
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for OnBus {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[test]
fn on_the_bus_a_timer_is_set_through_schedules_service_and_never_its_socket() {
    let mut schedule = OnBus::with(2, |_, index| if index == 0 { status() } else { commit(1) });
    let adapter = schedule.adapter();
    assert!(adapter.is_on_bus());
    assert!(!adapter.socket().exists());
    let got = adapter.call(
        "set_timer",
        &json!({"text":"Check the pasta","seconds":600}),
    );
    assert_eq!(got["ok"], true, "{got}");
    assert_eq!(got["result"]["id"], 1, "{got}");
    let asked = schedule.finish();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0]["op"], "status");
    assert_eq!(asked[1]["op"], "set");
    assert_eq!(asked[1]["guard"]["store_id"], STORE);
}

#[test]
fn on_the_bus_no_schedule_is_unavailable_at_once_never_uncertain() {
    let schedule = OnBus::nobody();
    let started = Instant::now();
    let got = schedule
        .adapter()
        .call("set_timer", &json!({"text":"x","seconds":600}));
    assert_eq!(got["code"], "unavailable", "{got}");
    assert!(started.elapsed() < DEADLINE, "{:?}", started.elapsed());
}

#[test]
fn on_the_bus_a_lost_answer_to_a_change_is_uncertain_and_never_asked_again() {
    let mut schedule = OnBus::with(
        2,
        |_, index| {
            if index == 0 { status() } else { Value::Null }
        },
    );
    let got = schedule
        .adapter()
        .call("set_timer", &json!({"text":"x","seconds":600}));
    assert_eq!(got["code"], "uncertain", "{got}");
    let asked = schedule.finish();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[1]["op"], "set");
}

#[test]
fn on_the_bus_a_read_answered_as_on_the_socket_lists_the_same() {
    let page = json!({"ok":true,"store_id":STORE,"revision":1,"items":[listed(1, "Call Ana".into())],"next_after_id":null});
    let answer = page.clone();
    let mut on_bus = OnBus::with(1, move |_, _| answer.clone());
    let mut script = Script::new(vec![page]);
    let plain = |adapter: Adapter| {
        adapter
            .with_hidden(false)
            .call("list_reminders", &json!({}))
    };
    let from_bus = plain(on_bus.adapter());
    let from_socket = plain(script.adapter());
    assert_eq!(from_bus["ok"], true, "{from_bus}");
    assert_eq!(from_bus, from_socket);
    assert_eq!(on_bus.finish(), script.finish());
}
