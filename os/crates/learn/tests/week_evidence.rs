//! An invented local day across the real page writer, reader and dated tool.
//! No model. This checks evidence reaching a question, never the spoken reply.
use pai_memory::{Options, days::Days, days_protocol, pages::Pages, store::LocalTime, told};
use pai_mind::{
    bus_door::{self, Recalling},
    remembered::{self, Remembered},
};
use serde_json::{Value, json};

const DAY: u64 = 86_400_000;
// 25 December 2026 at 14:00 UTC+7.
const THEN: u64 = 1_797_905_100_000 + 3 * DAY + (4 * 60 + 55) * 60_000;
const NOW: u64 = THEN + DAY;

fn tell(store: &mut Days, ask: &Value) -> Value {
    let line = days_protocol::answer(store, ask.to_string().as_bytes(), NOW).line;
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(reply["ok"], true, "{reply}");
    reply
}

#[test]
fn an_incomplete_friday_and_the_conversations_behind_it() {
    let dir = tempfile::tempdir().unwrap();
    let zone = LocalTime::Offset(420);
    let mut store = Days::open(
        Options {
            dir: dir.path().join("memory"),
            keep_days: 30,
            local: LocalTime::Offset(420),
        },
        NOW,
    )
    .unwrap();
    let pages = Pages::open(&dir.path().join("memory"), LocalTime::Offset(420), 30).unwrap();
    assert_eq!(pages.day_name(THEN), "2026-12-25");
    for (i, note) in [
        "The desk was quiet.",
        "We discussed a book about Mara.",
        "Rain at the window.",
        "The map was printed.",
        "Music played.",
        "The map was printed.",
        "The kettle boiled.",
        "The map was printed.",
        "A parcel arrived.",
        "The map was printed.",
        "The sky cleared.",
        "We played a game.",
        "The lights went out.",
    ]
    .iter()
    .enumerate()
    {
        assert!(pages.note(THEN + i as u64 * 60_000, note).unwrap());
    }
    let lines = [
        (0, "Did you finish the book about Mara?", "Not yet."),
        (2, "Hi, I'm Dora. I just got here.", "Hello."),
        (4, "Remember the blue gate.", "I'll send the map."),
        (
            6,
            "I'm Sami, nice to meet you. I brought some pears.",
            "Welcome.",
        ),
        (8, "Keep the blue gate in mind.", "Okay."),
    ];
    for (minute, heard, said) in lines {
        tell(
            &mut store,
            &json!({"op":"append","heard":heard,"said":said,"at_unix_ms": THEN + minute * 60_000}),
        );
    }
    for (at, text) in [
        (THEN - DAY, "yellow key"),
        (THEN + 240_000, "the blue gate"),
        (NOW, "purple door"),
    ] {
        tell(
            &mut store,
            &json!({"op":"remember","at_unix_ms":at,"text":text}),
        );
    }
    let shared = told::now(&pages, &mut store, None, &told::Names::new(), NOW).unwrap();
    let [friday] = &shared.week.days[..] else {
        panic!("expected one earlier day")
    };
    assert_eq!(friday.day, "2026-12-25");
    assert_eq!(friday.text.matches("The map was printed.").count(), 4);
    let read = Remembered {
        week: Some(shared.week),
        today: Some(shared.today),
        person: None,
    }
    .told();
    assert_eq!(read.matches("The map was printed.").count(), 1);
    assert!(read.contains("14:03, 14:05, 14:07, 14:09"));
    assert!(!read.contains("Dora") && !read.contains("Sami") && !read.contains("blue gate"));
    for person in [None, Some("p-0123456789abcdef".to_string())] {
        let find = |store: &mut Days, args: Value| {
            let asked = remembered::asked_for("friday", person.clone(), &args).unwrap();
            let answer = tell(store, &bus_door::recall_ask(&asked));
            bus_door::recalled_lines(&answer, Some((&zone, NOW)), Recalling::ThinkingBack)
                .join("\n")
        };
        let dated = find(&mut store, json!({"from":"2026-12-25"}));
        for item in [
            "I'm Dora",
            "I'm Sami",
            "the blue gate",
            "I'll send the map.",
        ] {
            assert!(dated.contains(item), "{dated}");
        }
        assert!(!dated.contains("yellow key") && !dated.contains("purple door"));
        let words = find(
            &mut store,
            json!({"words":"Did anybody come by yesterday?"}),
        );
        eprintln!(
            "visits: words={} day={} kept={} promise={}",
            ["I'm Dora", "I'm Sami"]
                .iter()
                .filter(|phrase| words.contains(**phrase))
                .count(),
            ["I'm Dora", "I'm Sami"]
                .iter()
                .filter(|phrase| dated.contains(**phrase))
                .count(),
            dated.contains("the blue gate"),
            dated.contains("I'll send the map.")
        );
    }
}
