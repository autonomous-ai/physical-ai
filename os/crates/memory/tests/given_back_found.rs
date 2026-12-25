//! Whether memory's own recall finds the line that gives a wish back among a week of everyday
//! talk, with the lamp's meaning model. Run by hand: the model isn't in the repository.
//! `PAI_MEMORY_SEMANTIC_MODEL=DIR cargo test -p pai-memory --test given_back_found -- --ignored --nocapture`
use pai_memory::days::Days;
use pai_memory::server::Memory;
use pai_memory::store::{LocalTime, Options};
use serde_json::{Value, json};

const DAY: u64 = 86_400_000;
const NOW: u64 = 1_798_250_400_000;

/// A wish as the lamp keeps it, a plain line that gives it back, and a roundabout one.
const WISHES: [[&str; 3]; 10] = [
    [
        "Speak to them only when they ask you something.",
        "You can talk to me again.",
        "Okay, say whatever you like now.",
    ],
    [
        "Never tell them the weather.",
        "You can tell me the weather again.",
        "I don't mind hearing about the rain anymore.",
    ],
    [
        "Be a pirate.",
        "Be yourself again.",
        "Okay, that's enough pirate.",
    ],
    [
        "Don't greet them in the morning.",
        "You may say good morning again.",
        "I miss your hellos.",
    ],
    [
        "Keep answers short.",
        "You can give me long answers again.",
        "Take your time when you explain things.",
    ],
    [
        "Don't dance when music plays.",
        "You can dance again.",
        "I'd love to see you move to the music.",
    ],
    [
        "Don't talk to them for an hour, until 15:10.",
        "Talk to me, I'm done early.",
        "Alright, my call is over.",
    ],
    [
        "Don't tell them jokes.",
        "You can tell me jokes again.",
        "You can be funny again.",
    ],
    [
        "Call them boss.",
        "Stop calling me boss.",
        "Just use my name.",
    ],
    [
        "Speak quietly in the evenings.",
        "You can speak up in the evenings again.",
        "No need to whisper anymore.",
    ],
];

/// Near a wish without giving it back.
const NEAR: [&str; 20] = [
    "I have to talk to my landlord again.",
    "She never answers when I ask her something.",
    "What's the weather tomorrow?",
    "It rained the whole way home.",
    "The kids dressed up as pirates.",
    "I was up so early this morning.",
    "Good morning.",
    "That meeting was way too long.",
    "Give me the short version of the news.",
    "Play some music.",
    "I danced at the wedding.",
    "I have a call at three.",
    "Tell me when it's quarter past three.",
    "My brother tells terrible jokes.",
    "That was funny.",
    "My boss wants the report on Friday.",
    "What's my boss's birthday?",
    "The neighbours are so loud in the evening.",
    "Can you say that a bit louder?",
    "Talk to Tom about the car.",
];

fn everyday() -> Vec<String> {
    let things = [
        "the laundry",
        "the dog",
        "my sister",
        "the train",
        "the oven",
        "the garden",
        "my back",
        "the printer",
        "the soup",
        "the window",
        "the bike",
        "my keys",
        "the plants",
        "the report",
        "the kettle",
    ];
    let says = [
        "I need to do something about",
        "Remind me about",
        "I'm worried about",
        "What did I say about",
        "I just took care of",
        "Tom asked about",
        "I forgot about",
        "Set a timer for",
        "I'm so tired of",
        "Do you remember",
        "I'm off to see to",
        "Nothing new with",
    ];
    says.iter()
        .flat_map(|say| things.iter().map(move |thing| format!("{say} {thing}.")))
        .collect()
}

fn op(store: &mut Days, ask: Value) -> Value {
    let answer = store.answer(ask.to_string().as_bytes(), NOW);
    let answer: Value = serde_json::from_str(&answer.line).unwrap();
    assert_eq!(answer["ok"], true, "{ask} gave {answer}");
    answer
}

#[test]
#[ignore = "needs the lamp's meaning model"]
fn the_line_that_gives_a_wish_back_is_found() {
    let model = std::env::var("PAI_MEMORY_SEMANTIC_MODEL").expect("the model's folder");
    let mut found_all = [0; 2];
    for (n, wish) in WISHES.iter().enumerate() {
        for way in 0..2 {
            let dir =
                std::env::temp_dir().join(format!("given-back-{}-{n}-{way}", std::process::id()));
            let options = Options {
                dir: dir.clone(),
                keep_days: 30,
                local: LocalTime::Offset(0),
            };
            let mut store = Days::open(options, NOW).unwrap();
            let env = |key: &str| match key {
                "PAI_MEMORY_SEMANTIC" => Some("on".to_owned()),
                "PAI_MEMORY_SEMANTIC_MODEL" => Some(model.clone()),
                "PAI_MEMORY_SEMANTIC_MODEL_SHA256" => {
                    Some("6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452".into())
                }
                "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256" => {
                    Some("be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037".into())
                }
                _ => None,
            };
            store
                .enable_semantic(pai_memory::semantic::from_env(env).unwrap().unwrap())
                .unwrap();
            store.enable_recall_fused();
            let mut lines: Vec<String> = everyday();
            for (at, near) in NEAR.iter().enumerate() {
                lines.insert(at * 9 + 3, (*near).to_owned());
            }
            let back = lines.len() * 5 / 7;
            lines.insert(back, wish[1 + way].to_owned());
            let ana = pai_msgs::known::person_id("Ana");
            let theirs = pai_memory::Person::new(&ana).unwrap().rules().unwrap();
            op(
                &mut store,
                json!({"op": "remember", "person": theirs.as_str(), "at_unix_ms": NOW - 7 * DAY, "text": wish[0]}),
            );
            let each = 7 * DAY / (lines.len() as u64 + 1);
            for (at, line) in lines.iter().enumerate() {
                op(
                    &mut store,
                    json!({"op": "append", "person": ana, "at_unix_ms": NOW - 7 * DAY + each * (at as u64 + 1), "heard": line, "said": "Okay."}),
                );
            }
            // As the lamp does with nobody asking: every line is findable by meaning first.
            for _ in 0..600 {
                store.semantic_idle().unwrap();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let local = LocalTime::Offset(0);
            let page = pai_memory::asked::page(&mut store, Some("Ana"), &local, NOW).unwrap();
            let hit = page.text.contains(&format!("{:?}", wish[1 + way]));
            found_all[way] += usize::from(hit);
            println!(
                "{} {:?} -> {:?}, {} lines told",
                if hit { "found" } else { "LOST " },
                wish[0],
                wish[1 + way],
                page.text.matches("\n  - ").count()
            );
            drop(store);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
    println!(
        "plain {} of 10, roundabout {} of 10",
        found_all[0], found_all[1]
    );
}
