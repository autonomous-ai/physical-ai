//! An invented day for a count of questions about the missing morning.
//! Run offline with cargo run --locked -p pai-learn --example earlier.
//! Both prompts use the same notes. The answers come only from dated recall.
use pai_memory::{Options, days::Days, days_protocol, pages::Pages, store::LocalTime, told};
use pai_mind::{
    bus_door::{self, Recalling},
    remembered::{self, Remembered},
};
use serde_json::{Value, json};

fn main() {
    // 26 December 2026, 00:00 local time at UTC+7.
    let midnight: u64 = 1_797_905_100_000 + (4 * 24 * 60 - 545) * 60_000;
    let now = midnight + 332 * 60_000;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("memory");
    let zone = LocalTime::Offset(420);
    let mut memory = Days::open(
        Options {
            dir: path.clone(),
            keep_days: 30,
            local: LocalTime::Offset(420),
        },
        now,
    )
    .unwrap();
    let pages = Pages::open(&path, LocalTime::Offset(420), 30).unwrap();
    let day = pages.day_name(now);
    assert_eq!(day, "2026-12-26");
    let cases = [
        (
            5,
            "I put the spare key inside a green mitten.",
            "Where did I leave the key just after midnight?",
            "green mitten",
        ),
        (
            22,
            "The guest room needs a lavender curtain.",
            "What colour curtain did I want at twelve twenty-two this morning?",
            "lavender",
        ),
        (
            44,
            "The train for the coast leaves from platform eleven.",
            "Which platform did I mention around 00:45 today?",
            "eleven",
        ),
        (
            65,
            "I finished the model sailboat.",
            "What did I finish a little after one this morning?",
            "sailboat",
        ),
        (
            83,
            "The kitten is asleep in a wicker basket.",
            "Where was the kitten at 1:23 this morning?",
            "wicker basket",
        ),
        (
            122,
            "I decided to bake walnut bread.",
            "What was I planning to bake at two this morning?",
            "walnut",
        ),
        (
            160,
            "I promised to water the orchids.",
            "What plants was I going to water when we talked at 2:40?",
            "orchids",
        ),
        (
            181,
            "I moved the blue folder to the piano bench.",
            "Where did I move the folder at three today?",
            "piano bench",
        ),
        (
            204,
            "I painted the garden gate coral.",
            "What colour did I paint the gate around 3:25 today?",
            "coral",
        ),
        (
            226,
            "I packed a compass for the hike.",
            "What did I pack for the hike at 03:46?",
            "compass",
        ),
    ];
    for (minute, words, _, _) in cases {
        let at = midnight + minute * 60_000;
        assert!(pages.note(at, words).unwrap());
        let request = json!({"op":"append","heard":words,"said":"I see.","at_unix_ms":at});
        let result = days_protocol::answer(&mut memory, request.to_string().as_bytes(), now);
        assert_eq!(
            serde_json::from_str::<Value>(&result.line).unwrap()["ok"],
            true
        );
    }
    // 154 notes. Ninety whole rows of 91 bytes fit, leaving just two bytes.
    for n in 0..144 {
        let minute = if n < 54 { 227 + n / 4 } else { 243 + n - 54 };
        let note = format!(
            "A quiet desk. Log entry {n:03}. The lamp was on. Nothing else changed by the window."
        );
        assert!(note.len() <= 82);
        let note = format!("{note}{}", ".".repeat(82 - note.len()));
        assert!(pages.note(midnight + minute * 60_000, &note).unwrap());
    }
    let snapshot = told::now(&pages, &mut memory, None, &told::Names::new(), now).unwrap();
    assert!(snapshot.today.earlier);
    assert!(snapshot.today.text.starts_with("- 04:03 "));
    assert_eq!(snapshot.today.text.len(), 8190);
    let mut page = Remembered {
        today: Some(snapshot.today),
        ..Default::default()
    };
    let after = page.told();
    page.today.as_mut().unwrap().earlier = false;
    let before = page.told();
    let asked = remembered::asked_for("morning", None, &json!({"from":day})).unwrap();
    let ask = bus_door::recall_ask(&asked);
    let line = days_protocol::answer(&mut memory, ask.to_string().as_bytes(), now).line;
    let answer = serde_json::from_str(&line).unwrap();
    let found = bus_door::found(&answer, Some((&zone, now)), Recalling::ThinkingBack);
    let recall = remembered::told(found, false);
    let mut questions = vec![];
    for (_, _, question, key) in cases {
        assert!(!before.contains(key) && !after.contains(key));
        assert!(recall.to_string().contains(key), "{key}");
        questions.push(json!({"question":question,"key":key}));
    }
    println!(
        "{}",
        json!({"at":"2026-12-26 05:32 UTC+7","cases":questions,"before":before,"after":after,"tool":remembered::tool(),"recall":recall})
    );
}
