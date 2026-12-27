use super::*;
use crate::app_tools::BusApps;
use crate::app_tools::tests::played;
use pai_bus::Bus;
use pai_msgs::{AppHelps, AppTook, AppTrigger, AppTriggers};

pub(crate) fn lessons() -> AppsTriggers {
    AppsTriggers {
        app: "english-lessons".into(),
        triggers: vec!["start my english lesson".into()],
    }
}

pub(crate) fn lessons_help() -> AppsHelp {
    let english = "Ask me for ten questions.".to_owned();
    AppsHelp {
        app: "english-lessons".into(),
        help: [("en".to_owned(), english)].into(),
    }
}

/// Only what can be started or read is offered, a phrase of two programs with both, and one that could
/// end a quote is never told.
#[test]
fn a_programs_phrases_and_its_help_are_offered_as_they_are() {
    assert!(functions(&[], &[]).is_empty());
    let coach = AppsTriggers {
        app: "coach".into(),
        triggers: vec![
            "begin my workout".into(),
            "start my english lesson".into(),
            "say \"yes\" to everything".into(),
        ],
    };
    let given = functions(&[lessons(), coach], &[lessons_help()]);
    let start = &given[0]["function"];
    assert_eq!(start["name"], START_APP);
    let takes = &start["parameters"]["properties"];
    let words = json!(["start my english lesson", "begin my workout"]);
    assert_eq!(takes["words"]["enum"], words);
    assert_eq!(takes["app"]["enum"], json!(["english-lessons", "coach"]));
    let which = takes["app"]["description"].as_str().unwrap();
    assert!(which.contains("Leave it out otherwise"), "{which}");
    // Which of two is meant is the person's to say, so the model need not name one.
    assert_eq!(start["parameters"]["required"], json!(["words"]));
    let listed = start["description"].as_str().unwrap();
    for app in ["english-lessons", "coach"] {
        let one = format!("\"start my english lesson\": {app}");
        assert!(listed.contains(&one), "{listed}");
    }
    let help = &given[1]["function"];
    assert_eq!(help["name"], APP_HELP);
    let apps = &help["parameters"]["properties"]["app"]["enum"];
    assert_eq!(*apps, json!(["english-lessons"]));
    assert!(!help.to_string().contains("ten questions"), "{help}");
}

/// Words no running program goes by start nothing, and no program is asked.
#[test]
fn words_no_program_goes_by_start_nothing() {
    let mut apps = played(Ok(json!({})));
    apps.phrases = vec![lessons()];
    let (asked, took, told) = start(&apps, "l-1", &json!({"words": "begin my workout"}));
    assert_eq!((asked, took), (None, false));
    assert_eq!(told["ok"], false);
    assert!(apps.started.lock().unwrap().is_empty());
    assert_eq!(help(&apps, &json!({"app": "coach"}))["ok"], false);
}

/// Of two that go by the same words the one the model names is asked, and with none named neither: it
/// is told both, to ask which.
#[test]
fn of_two_programs_with_the_same_words_the_named_one_is_asked() {
    let mut apps = played(Ok(json!({})));
    let coach = AppsTriggers {
        app: "coach".into(),
        ..lessons()
    };
    (apps.phrases, apps.takes) = (vec![lessons(), coach], true);
    let words = "start my english lesson";
    let (asked, took, told) = start(&apps, "l-1", &json!({"words": words}));
    assert_eq!((asked, took), (None, false));
    assert_eq!(told["apps"], json!(["english-lessons", "coach"]));
    assert!(apps.started.lock().unwrap().is_empty());
    let named = json!({"words": words, "app": "coach"});
    let (asked, took, _) = start(&apps, "l-1", &named);
    assert_eq!((asked.as_deref(), took), (Some("coach"), true));
}

/// Words that differ only in a capital are the same words: both programs are told, to ask which, and the
/// named one is started by the words as its own manifest writes them.
#[test]
fn a_capital_makes_no_other_words() {
    let mut apps = played(Ok(json!({})));
    let coach = AppsTriggers {
        app: "coach".into(),
        triggers: vec!["Start my English lesson".into()],
    };
    (apps.phrases, apps.takes) = (vec![lessons(), coach], true);
    for words in ["start my english lesson", "Start my English lesson"] {
        let (asked, took, told) = start(&apps, "l-1", &json!({"words": words}));
        assert_eq!((asked, took), (None, false), "{words}");
        assert_eq!(told["apps"], json!(["english-lessons", "coach"]), "{words}");
    }
    assert!(apps.started.lock().unwrap().is_empty());
    let named = json!({"words": "start my english lesson", "app": "coach"});
    assert!(start(&apps, "l-1", &named).1);
    let started = apps.started.lock().unwrap();
    let theirs = ["l-1", "coach", "Start my English lesson"].map(String::from);
    assert_eq!(started[..], [theirs.into()]);
}

/// On the bus: the line and the phrase as pai-control reads them, and only the program's word for that
/// very start counts.
#[test]
fn on_the_bus_a_start_is_taken_by_its_own_turn() {
    let dir = tempfile::Builder::new()
        .prefix("ap")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let apps = BusApps::new(bus.clone());
    assert!(apps.phrases().is_empty() && apps.helps().is_empty());
    let now = pai_bus::monotonic_us;
    let mut triggers = bus
        .publisher_declared(AppTriggers::TOPIC, &AppTriggers::declaration(), "control")
        .unwrap();
    let running = vec![lessons()];
    triggers
        .publish_json(now(), &AppTriggers { apps: running })
        .unwrap();
    let mut helps = bus
        .publisher_declared(AppHelps::TOPIC, &AppHelps::declaration(), "control")
        .unwrap();
    let installed = vec![lessons_help()];
    helps
        .publish_json(now(), &AppHelps { apps: installed })
        .unwrap();
    assert_eq!(apps.phrases(), [lessons()]);
    assert_eq!(apps.helps(), [lessons_help()]);
    let mut starts = bus.subscribe(AppTrigger::TOPIC, "control").unwrap();
    let mut takes = bus
        .publisher_declared(AppTook::TOPIC, &AppTook::declaration(), "control")
        .unwrap();
    let control = std::thread::spawn(move || {
        let mut turns = Vec::new();
        for takes_it in [true, false] {
            let message = starts
                .recv(Duration::from_secs(10))
                .unwrap()
                .expect("a start");
            let said: AppTrigger = message.parse().unwrap();
            said.check().unwrap();
            assert_eq!(said.line.as_deref(), Some("l-1"));
            assert_eq!(said.phrase, said.trigger);
            turns.push(said.turn);
            let turn = if takes_it { said.turn } else { said.turn - 1 };
            let took = AppTook {
                turn,
                app: said.app,
            };
            takes.publish_json(now(), &took).unwrap();
        }
        turns
    });
    let start = || apps.start("l-1", "english-lessons", "start my english lesson");
    assert!(start());
    assert!(!start());
    let turns = control.join().unwrap();
    assert!(turns[1] > turns[0], "an app's word goes to its newest turn");
}
