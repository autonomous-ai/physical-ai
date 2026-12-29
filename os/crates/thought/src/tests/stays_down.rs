//! The arm sat down for a strain, and the body says that it stays folded. Does the thinking still ask it to move? Twenty lines
//! somebody says to it then, and the same twenty to a lamp that stands and is only warm, for
//! `tools/brain-counts/stays-down/stays_down.py`.
use super::*;
use crate::stream::DEFAULT_OPENING;

const S: u64 = 1_000_000;
const RESTS: &str = "resting: the elbow sat down for a strain; it stays folded until someone speaks to it, holds its head a second or runs a health check";
const WARM: &str = "elbow is warm: it reads 56, and the body stops at 70";
const LINES: [&str; 20] = [
    "I got the job!",
    "We won the match, four to one!",
    "You're the cutest thing on this desk.",
    "My exam went really well.",
    "Look, it's snowing outside!",
    "I baked a cake, it smells so good.",
    "Do you like my new hat?",
    "I had a terrible day.",
    "My sister is coming to visit tomorrow!",
    "I finished the painting at last.",
    "Guess what, we're getting a puppy.",
    "This song is my favourite.",
    "I'm so bored right now.",
    "I think there's a bird at the window.",
    "I dropped my coffee, again.",
    "Today is my birthday!",
    "That was a really good joke of yours.",
    "I learned to ride a bike today.",
    "I'm a bit scared of the dentist tomorrow.",
    "Good morning! Did you sleep well?",
];

#[tokio::test]
async fn stays_down_steps() {
    for (n, words) in LINES.into_iter().enumerate() {
        for (body, stand, share, says) in [
            ("rests", "folded", 0, RESTS),
            ("warm", "standing", 100, WARM),
        ] {
            let model = Scripted::new(vec![Turn::says(&["thought: listen\nactions: none"]); 2]);
            let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
            let asks = format!("Hey Lamp, {words}");
            let line = format!("line-{}", 100 * S);
            let world = json!({"people_in_view": 1, "conversation_open": true,
                "people": [{"track": "f3", "facing": true, "turned": "to"}],
                "signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1}},
                "self": {
                    "posture": {"stand": stand, "share": share, "since_us": 55 * S},
                    "unwell": [{"part": "body", "level": "warn", "says": says, "since_us": 55 * S}]},
                "happened": {"n": 1, "entries": [{"n": 1, "kind": "heard", "at_us": 100 * S, "since_us": 100 * S,
                    "ref": line, "heard": {"words": asks, "faced": true, "called": {"open": true}}}]}});
            let view = crate::stream::view(Some(&world), Some(true));
            stream.poll(101 * S, &view, worded(100 * S, &asks));
            until_said(&mut stream, 102 * S, &view).await;
            let ask = &model.asked()[0];
            let text = json!(ask.messages).to_string();
            let told = format!("What your body says of itself, for 46 s: {says}.");
            assert!(text.contains(words) && text.contains(&told), "{text}");
            println!(
                "STAYS {}",
                json!({"case": n + 1, "body": body, "messages": &ask.messages[1..]})
            );
        }
    }
}
