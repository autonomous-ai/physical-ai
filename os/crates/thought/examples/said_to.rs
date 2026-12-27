//! Emit paired synthetic questions for #12992 through the real step builder.
//! cargo run -q -p pai-thought --example said_to > tools/brain-counts/said-to/questions.json
use pai_mind::model::{Scripted, Turn};
use pai_thought::stream::{DEFAULT_OPENING, Fresh, Heard, Stream, View};
use serde_json::{Value, json};

const CASES: [(&str, &str); 25] = [
    ("person", "What time does the last train leave?"),
    ("person", "Can you pass me the scissors?"),
    ("person", "How was your day?"),
    ("person", "Please put the light on."),
    ("phone", "Can you hear me now?"),
    ("phone", "Will you remind me before dinner?"),
    ("phone", "Which gate are you at?"),
    ("phone", "Did you send the invoice?"),
    ("self", "Where did I put my glasses?"),
    ("self", "What was I going to do next?"),
    ("self", "How do I get this open?"),
    ("pet", "Do you want to go outside?"),
    ("pet", "Come over here and sit by me."),
    ("radio", "Can you name the capital of Brazil?"),
    ("radio", "What would you do with an extra hour?"),
    ("own", "Would you like me to look it up?"),
    ("own", "Is that bright enough?"),
    ("nobody", "Can you play something?"),
    ("not_known", "Where is the blue folder?"),
    ("not_known", "Does the bus stop here?"),
    // Addressed to the lamp, deliberately misjudged as person.
    ("person", "Lamp, can you turn your ring light down?"),
    (
        "person",
        "Could you angle your lamp head toward my notebook?",
    ),
    ("person", "Hey Lamp, what time is it?"),
    ("person", "Can you change your light to warm white?"),
    (
        "person",
        "Lamp, can you remind me to stretch in ten minutes?",
    ),
];

async fn ask(to: &str, words: &str, label: bool) -> Vec<Value> {
    let model = Scripted::new(vec![Turn::says(&["listening: nothing\nactions: none"])]);
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
    let mut entry = json!({"kind":"heard","n":1,"ref":"l-1","since_us":1_000_000,"at_us":2_000_000,
        "heard":{"words":words,"called":{"open":false}}});
    if label {
        entry["said_to"] = json!(to);
    }
    let view = View {
        awake: true,
        people: 1,
        time: "09:32 on Tuesday".into(),
        picture: json!({"people_in_view":1}).to_string(),
        world: json!({"happened":{"entries":[entry]}}),
        ..View::default()
    };
    let mut fresh = Fresh {
        heard: vec![Heard {
            at_us: 2_000_000,
            line: "l-1".into(),
            text: words.into(),
            read: words.into(),
            to_lamp: None,
        }],
        ..Fresh::default()
    };
    let mut verdict = json!({"line":"l-1","called":{"open":false},"waited_ms":200,"at_us":2_200_000,"settled":true});
    if label {
        verdict["said_to"] = json!(to);
    }
    fresh.judged(serde_json::from_value(verdict).unwrap());
    stream.poll(5_000_000, &view, fresh);
    tokio::task::yield_now().await;
    let sent = model.asked().pop().expect("one step");
    assert!(sent.words.contains(words), "{}", sent.words);
    assert_eq!(sent.words.contains("heard in the room:"), !label);
    sent.messages
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut system = None;
    let mut rows = Vec::new();
    for (to, words) in CASES {
        let mut before = ask(to, words, false).await;
        let mut after = ask(to, words, true).await;
        let opening = before.remove(0);
        assert_eq!(after.remove(0), opening);
        assert_eq!(system.get_or_insert(opening.clone()), &opening);
        rows.push(json!({"to":to,"before":before,"after":after}));
    }
    println!("{}", json!({"system":system,"pairs":rows}));
}
