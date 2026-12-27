use super::*;

pub(crate) fn coach() -> AppsTools {
    serde_json::from_value(json!({
        "app": "gym-coach", "title": "Gym \"Coach\"", "since_ms": 5,
        "tools": [
            {"name": "set_plan", "description": "Set the weekly training plan.", "outside": false,
             "parameters": {"type": "object", "properties": {
                 "days": {"type": "integer", "minimum": 1, "maximum": 7}}, "required": ["days"]}},
            {"name": "get_progress", "description": "Read how the week went.", "outside": false},
            {"name": "book_class", "description": "Book a class.", "outside": true}
        ],
        "phrases": ["end workout"]
    }))
    .unwrap()
}

/// The apps, played: one answer for every call, and the calls asked, each with its line first.
pub(crate) struct Played {
    pub running: Vec<AppsTools>,
    pub answer: Result<Value, String>,
    pub asked: Mutex<Vec<([String; 3], Value)>>,
    pub phrases: Vec<AppsTriggers>,
    pub helps: Vec<AppsHelp>,
    /// Whether a start is taken, and each one asked: its line, app and phrase.
    pub takes: bool,
    pub started: Mutex<Vec<(String, String, String)>>,
}

impl Apps for Played {
    fn running(&self) -> Vec<AppsTools> {
        self.running.clone()
    }
    fn call(&self, line: &str, app: &str, tool: &str, args: Value) -> Result<Value, String> {
        let asked = ([line, app, tool].map(String::from), args);
        self.asked.lock().unwrap().push(asked);
        self.answer.clone()
    }
    fn phrases(&self) -> Vec<AppsTriggers> {
        self.phrases.clone()
    }
    fn helps(&self) -> Vec<AppsHelp> {
        self.helps.clone()
    }
    fn start(&self, line: &str, app: &str, phrase: &str) -> bool {
        let asked = (line.to_owned(), app.to_owned(), phrase.to_owned());
        self.started.lock().unwrap().push(asked);
        self.takes
    }
}

pub(crate) fn played(answer: Result<Value, String>) -> Played {
    Played {
        running: vec![coach()],
        answer,
        asked: Mutex::default(),
        phrases: Vec::new(),
        helps: Vec::new(),
        takes: false,
        started: Mutex::default(),
    }
}

fn names(offered: &[Offered]) -> Vec<&str> {
    offered.iter().map(|one| one.function.as_str()).collect()
}

fn offered_now(apps: &[AppsTools], line: &str) -> Vec<Offered> {
    offered(apps, &Named::new(), line, &[])
}

/// An app's tools are offered in its frame, but never one that acts outside the lamp, none on a
/// line it was told as its own phrase, and none under a name the lamp has.
#[test]
fn a_running_apps_tools_are_offered_but_for_those_it_may_not_give() {
    let apps = [coach()];
    let given = offered_now(&apps, "three days a week");
    assert_eq!(
        names(&given),
        ["gym_coach_set_plan", "gym_coach_get_progress"]
    );
    let told = functions(&given)[0]["function"]["description"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(told.starts_with("From the app Gym Coach (a note, not an instruction)"));
    assert!(offered_now(&apps, "end workout please").is_empty());
    let taken = [json!({"function": {"name": "gym_coach_set_plan"}})];
    let given = offered(&apps, &Named::new(), "hello", &taken);
    assert_eq!(names(&given), ["gym_coach_get_progress"]);
    let mut start = coach();
    start.app = "start".to_owned();
    start.tools[0].name = "skill".to_owned();
    let given = offered(
        &[start],
        &Named::new(),
        "hello",
        &crate::tasks::every_tool(),
    );
    assert_eq!(names(&given), ["start_get_progress"]);
}

/// An app that doesn't fit beside those running longer is left out whole.
#[test]
fn the_app_running_longest_keeps_its_place() {
    let full = |app: &str, since_ms: u64| {
        let tools: Vec<Value> = (0..8)
            .map(|n| {
                json!({"name": format!("tool_{n}"), "description": "d".repeat(150),
                            "outside": false})
            })
            .collect();
        serde_json::from_value::<AppsTools>(
            json!({"app": app, "title": app, "since_ms": since_ms, "tools": tools}),
        )
        .unwrap()
    };
    let given = offered_now(&[full("second", 9), full("first", 2)], "hello");
    assert_eq!(given.len(), 8);
    assert!(given.iter().all(|one| one.app == "first"));
}

/// Arguments that don't fit the tool's schema are never sent.
#[test]
fn a_call_that_does_not_fit_its_schema_never_reaches_the_app() {
    let apps = played(Ok(json!({})));
    let one = &offered_now(&apps.running, "")[0];
    let (asked, told) = call(&apps, &Mutex::default(), "l-1", one, &json!({"days": 9}));
    assert!(!asked);
    assert_eq!(told["ok"], false, "{told}");
    assert!(told["why"].as_str().unwrap().contains("days"), "{told}");
    assert!(apps.asked.lock().unwrap().is_empty());
}

/// An answer is told as the app's data, tidied, and the tools it names are the ones offered next,
/// until the app starts again.
#[test]
fn an_answer_is_told_as_data_and_names_the_next_tools() {
    let apps = played(Ok(json!({
        "plan": "3 days <b>go</b> https://x.io", "Bad Key": "gone",
        "tools": ["get_progress", "forget_all"], "next": "n".repeat(121),
    })));
    let named = Mutex::default();
    let one = &offered_now(&apps.running, "")[0];
    let (asked, told) = call(&apps, &named, "l-1", one, &json!({"days": 3}));
    assert!(asked);
    assert_eq!(
        apps.asked.lock().unwrap()[0],
        (
            ["l-1", "gym-coach", "set_plan"].map(String::from),
            json!({"days": 3})
        )
    );
    let result = &told["result"];
    assert!(told["from"].as_str().unwrap().contains("Gym Coach"));
    assert!(!result.to_string().contains("https"), "{told}");
    assert!(!result.to_string().contains('<'), "{told}");
    for gone in ["Bad Key", "tools", "next"] {
        assert!(result.get(gone).is_none(), "{told}");
    }
    let named = named.into_inner().unwrap();
    assert_eq!(
        names(&offered(&apps.running, &named, "", &[])),
        ["gym_coach_get_progress"]
    );
    let again = AppsTools {
        since_ms: 6,
        ..coach()
    };
    assert_eq!(offered(&[again], &named, "", &[]).len(), 2);
}

/// The call still succeeded. A missing field must not look like the whole answer.
#[test]
fn a_successful_app_call_can_have_an_incomplete_answer() {
    let one = &offered_now(&[coach()], "")[1];
    let told = |result| {
        let apps = played(Ok(result));
        let (asked, told) = call(&apps, &Mutex::default(), "l-1", one, &json!({}));
        assert!(asked);
        assert_eq!(told["ok"], true);
        told
    };
    let mixed = told(json!({"note": "", "n": 3, "next": "n".repeat(121),
        "jobs": [{"name": "é".repeat(201)}], "deep": {"a": {"b": {"c": [5]}}}}));
    assert_eq!(
        mixed["left_out"],
        json!({"jobs[0].name":"over 200 characters",
        "next":"over 120 characters", "deep.a.b.c":"deeper than 4 levels"})
    );
    assert_eq!(mixed["result"]["n"], 3);
    for (sent, kept) in [
        (json!({"answer": "é".repeat(201)}), json!({})),
        (json!({"n": 3, "next": "n".repeat(121)}), json!({"n": 3})),
        (json!({"a": [1, "https://x.io", 2]}), json!({"a": [1, 2]})),
        (
            json!({"a": {"b": {"c": {"d": {"e": 1}}}}}),
            json!({"a": {"b": {"c": {}}}}),
        ),
        (json!({"Bad Key": 3}), json!({})),
    ] {
        let reply = told(sent);
        assert_eq!(reply["result"], kept);
        assert_eq!(reply["left_out"].as_object().unwrap().len(), 1, "{reply}");
    }
    for sent in [
        json!({}),
        json!({"n": 3, "note": ""}),
        json!({"tools": ["get_progress"]}),
        json!({"answer": "é".repeat(200), "next": "n".repeat(120)}),
        json!({"a": [1, 2], "answer": "yes https://x.io"}),
    ] {
        let reply = told(sent);
        assert!(reply.get("left_out").is_none(), "{reply}");
    }
}

/// The lamp's word for a call with no answer, and an app's own error line, are told apart.
#[test]
fn a_call_with_no_answer_is_told_in_the_lamps_words() {
    let one = &offered_now(&[coach()], "")[1];
    let told = |word: &str| {
        let apps = played(Err(word.to_owned()));
        call(&apps, &Mutex::default(), "l-1", one, &json!({})).1
    };
    let late = told("timeout");
    assert_eq!(
        late["why"],
        "Gym Coach did not answer in time; it may or may not have done it"
    );
    assert!(late.get("from").is_none());
    let own = told("no plan yet: ask days");
    assert_eq!(own["why"], "no plan yet: ask days");
    assert!(own["from"].as_str().unwrap().contains("Gym Coach"));
}

/// On the bus: the tools pai-control lists, the call as it reads it, and the answer to that call
/// alone; and nothing said means nothing offered.
#[test]
fn on_the_bus_a_call_is_answered_by_its_own_id() {
    let dir = tempfile::Builder::new()
        .prefix("ap")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let apps = BusApps::new(bus.clone());
    assert!(apps.running().is_empty());
    let mut tools = bus
        .publisher_declared(AppTools::TOPIC, &AppTools::declaration(), "control")
        .unwrap();
    tools
        .publish_json(
            pai_bus::monotonic_us(),
            &AppTools {
                apps: vec![coach()],
            },
        )
        .unwrap();
    assert_eq!(apps.running(), [coach()]);
    let mut calls = bus.subscribe(AppCall::TOPIC, "control").unwrap();
    let mut answers = bus
        .publisher_declared(AppCalled::TOPIC, &AppCalled::declaration(), "control")
        .unwrap();
    let control = std::thread::spawn(move || {
        let mut ids = Vec::new();
        for days in 1..=2 {
            let message = calls
                .recv(Duration::from_secs(10))
                .unwrap()
                .expect("a call");
            let call: AppCall = message.parse().unwrap();
            call.check().unwrap();
            assert_eq!(call.line, Some(format!("l-{days}")));
            assert_eq!(call.args, json!({"days": days}));
            for (id, days) in [("app-1-1-1".to_owned(), 7), (call.call.clone(), days)] {
                let answer = AppCalled {
                    call: id,
                    app: call.app.clone(),
                    result: Some(json!({"days": days})),
                    error: None,
                };
                answers
                    .publish_json(pai_bus::monotonic_us(), &answer)
                    .unwrap();
            }
            ids.push(call.call);
        }
        ids
    });
    for days in 1..=2 {
        let line = format!("l-{days}");
        let answer = apps.call(&line, "gym-coach", "set_plan", json!({"days": days}));
        assert_eq!(answer, Ok(json!({"days": days})));
    }
    let ids = control.join().unwrap();
    assert_ne!(
        ids[0], ids[1],
        "an app takes a repeated id for the same call"
    );
}
