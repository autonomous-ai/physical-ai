//! Whether two pictures of the world (`world/state`) differ in anything a thought is told. The thinking asks its model once
//! something has changed, and not by the clock (the product owner, 30 Dec): this says what of the world's picture is a change.
//!
//! It weighs nothing: a fact that counts and differs is a change, whatever it means. What happens (a line, a touch, a sound, an
//! act that ended) comes to the thinking as an event of its own and begins a thought by itself, so it is no fact here.
//! **Left out** is what goes on by itself ([`LEFT_OUT`]): ages and clocks, a number that drifts, how a face lies in the picture,
//! what the lamp itself is doing or feels. Each field of the view stands in one of the two lists, and a new one in neither
//! turns a test red until somebody has said which.
use serde_json::{Value, json};

/// The facts that count, by the name [`ToldWorld::differs`] gives them, each with where it stands. One that isn't there is no value
/// like any other: that somebody has gone, or that a part no longer says anything, is a change too.
type Fact = (&'static str, fn(&Value) -> Value);

const FACTS: [Fact; 24] = [
    ("somebody is here", |w| w["here"]["someone"].clone()),
    // One more who sits down beside somebody, or one of them who has gone: a number that holds through each turn of the head.
    // From two on: of somebody alone the fact above says it, and whoever seldom looks up is "one" and not yet counted by turns.
    ("how many are here", |w| {
        json!(w["here"]["people"].as_u64().filter(|people| *people > 1))
    }),
    // Who comes, goes and is known are events, and held till they're sure: here each face lost for a look would be one more.
    ("a photo to ask about", |w| {
        let mut all = each(&w["people"], |one| one["photo"].clone());
        if let Some(all) = all.as_array_mut() {
            all.retain(|one| !one.is_null());
        }
        all
    }),
    ("a talk", |w| w["conversation_open"].clone()),
    ("what the talk waits for", |w| {
        w["signals"]["waits_for"]["what"].clone()
    }),
    ("somebody in need", |w| w["signals"]["in_need_us"].clone()),
    ("how they are at the desk", |w| {
        w["signals"]["desk"]["state"].clone()
    }),
    ("since when they sit", |w| {
        w["signals"]["desk"]["sitting_since_us"].clone()
    }),
    // A time that moves only as they are seen at it once more; a drink and a meal are counted, as their time moves with each look.
    ("what they do", |w| {
        let (seen, more) = (
            &w["signals"]["desk"]["last_seen"],
            &w["signals"]["desk"]["seen_more"],
        );
        json!([
            more["drank_times"],
            more["ate_times"],
            seen["break_us"].is_u64(),
            more["yawned_us"],
            more["stretched_us"],
            more["celebrated_us"],
            more["work"]["what"]
        ])
    }),
    ("music", |w| json!(w["heard"]["music_playing_s"].is_u64())),
    ("the room", |w| w["room"].clone()),
    ("the air", |w| {
        json!([w["air"]["feel"], w["air"]["dust"], w["air_unavailable"]])
    }),
    ("dark or light", |w| w["seen"]["light"]["dark"].clone()),
    // Its own glow, and a light of its own idea, are its own doing: only one that somebody wanted, or another part set. None at all is
    // no change from its own. What a skill paints is the skill's doing: that one has the light, and which.
    ("the light", |w| {
        let light = &w["self"]["light"];
        let idea = light["whose"] == "lamp" && light["asked_by"].is_null();
        if light.is_null() || light["whose"] == "mood" || idea {
            Value::Null
        } else if light["whose"] == "skill" {
            json!([light["whose"], light["skill"]])
        } else {
            json!([
                light["whose"],
                light["on"],
                light["colour"],
                light["level"],
                light["pattern"]
            ])
        }
    }),
    ("a hand", |w| {
        json!([
            w["self"]["hand"]["pushed"],
            w["signals"]["head"]["hand"],
            w["signals"]["held"].as_array().map_or(0, Vec::len)
        ])
    }),
    ("where somebody had it stand", |w| {
        let stand = &w["self"]["posture"];
        json!([
            stand["by_hand"],
            stand["waits_for_hand"],
            stand["asked"]["share"]
        ])
    }),
    ("what isn't well", |w| {
        json!([
            w["self"]["health"],
            each(&w["self"]["unwell"], |one| json!([
                one["part"],
                one["level"]
            ]))
        ])
    }),
    ("timers", |w| {
        json!([
            // By when it's due, which a snooze moves, and never by what is left of it.
            each(&w["self"]["timers"]["items"], |one| json!([
                one["id"],
                one["due_unix_ms"],
                one["text"],
                one["person"],
                one["yours"]
            ])),
            w["self"]["timers"]["more"],
            w["signals"]["due"]["id"]
        ])
    }),
    ("work", |w| {
        each(&w["self"]["tasks"], |one| {
            json!([
                one["id"],
                one["status"],
                one["waits_for"],
                one["blocked_by"],
                one["stop_requested"],
                one["untold"],
                one["asks"]
            ])
        })
    }),
    ("what may not be", |w| {
        json!([
            w["muted"],
            w["privacy"],
            w["quiet_hours"],
            w["signals"]["eyes_shut"]["why"],
            w["signals"]["told_to_wait"]["line"],
            each(&w["hold"], |one| one["scope"].clone())
        ])
    }),
    ("signing in", |w| {
        json!([
            w["self"]["sign_in"]["stands"],
            w["self"]["signed_out_since_us"].is_u64()
        ])
    }),
    ("its first day", |w| {
        let met = &w["self"]["meeting"];
        let had = [
            "began_ms",
            "ended_ms",
            "greeted_ms",
            "seen_ms",
            "face_ms",
            "petted_ms",
            "called_ms",
        ]
        .map(|one| met[one].is_u64());
        json!([
            had,
            met["updating"],
            w["self"]["first_start"],
            w["self"]["ready"]
        ])
    }),
    ("why its arm is down", |w| {
        w["signals"]["arm_seat"]["since_us"].clone()
    }),
    ("where it is", |w| w["zone"].clone()),
];

/// What of each in a list counts, in an order of its own, so that the same ones listed otherwise are no change.
fn each(list: &Value, fact: impl Fn(&Value) -> Value) -> Value {
    let mut all: Vec<Value> = list.as_array().into_iter().flatten().map(fact).collect();
    all.sort_by_key(Value::to_string);
    all.into()
}

/// What of one `world/state` counts, some hundred bytes of its 21,000: what the thinking keeps of the picture that its last
/// thought was asked with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToldWorld([Value; FACTS.len()]);

impl ToldWorld {
    /// Of `world/state` as it stands on the bus.
    pub fn of(world: &Value) -> Self {
        Self(FACTS.map(|(_, fact)| fact(world)))
    }

    /// The facts in which `now` differs from this one, by their names: none, and nothing has changed that a thought would be
    /// told. To be asked of the picture that the last thought had, not of the one a moment ago, so that what changes slowly
    /// adds up.
    pub fn differs(&self, now: &Self) -> Vec<&'static str> {
        (FACTS.iter().zip(self.0.iter().zip(&now.0)))
            .filter(|(_, (was, is))| was != is)
            .map(|((name, _), _)| *name)
            .collect()
    }
}

/// The fields that are no change by themselves, and why.
#[cfg(test)]
const LEFT_OUT: [(&str, &str); 7] = [
    (
        "at_ms seq news watching_s window_left_ms lamp_last_spoke_ms_ago since_us nobody_since_us heard_us felt_us unseen_since_us last_sign_us \
         last_heard_us laughed_ms_ago music_stopped_ms_ago spoke_ms_ago called_ms_ago raised_hand_ms_ago face_ms_ago here_s away_s again_us \
         sits_since_us stirred_us ready_us",
        "an age or a clock: it goes on by itself",
    ),
    (
        "people_in_view known_in_view facing_lamp facing turned face_at face ids track visit near person known faces body gone stood_up unwatched seen_empty familiar",
        "what this one look holds: that somebody comes, goes, turns or is known is an event, told once it has held",
    ),
    (
        "turn someone_talking speaking talking_to voices_recent line name verdict open stop stop_heard sudden touch press pat told rang happened",
        "something that happens: it comes as an event, or as a line, and begins a thought itself",
    ),
    (
        "doing last passed waiting sign lamp_last_spoke_kind talk looking keeps mind focus tasks_running",
        "the lamp's own doing: its end is told as an outcome, and work stands under `tasks`",
    ),
    (
        "mood motors listening",
        "it drifts, or comes and goes with the room",
    ),
    (
        "mute slide camera own_light",
        "the same is told by `muted`, `privacy`, `eyes_shut` and `light`",
    ),
    (
        "music_style_guess_best_first",
        "a guess that is made anew all the while",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn differs(was: &Value, now: &Value) -> Vec<&'static str> {
        ToldWorld::of(was).differs(&ToldWorld::of(now))
    }

    fn world() -> Value {
        json!({
            "at_ms": 1_000, "seq": 1, "people_in_view": 1, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "conversation_open": false, "room": "quiet", "muted": false, "quiet_hours": false, "privacy": "open", "zone": "Asia/Bangkok",
            "watching_s": 5, "news": "someone arrived 5 s ago",
            "here": {"someone": true, "since_us": 1},
            "people": [{"track": "f1", "ids": ["f1"], "face": {"n": 4, "ids": ["f1"]}, "visit": {"id": "visit-1-f1", "spoken": false},
                "known": false, "near": true, "facing": false, "speaking": false, "here_s": 5}],
            "air": {"feel": "fresh", "co2_ppm": 600, "pm2_5_ug_m3": 3.0, "dust": "not_elevated"},
            "heard": {"spoke_ms_ago": 900}, "seen": {"face_ms_ago": 0, "light": {"dark": false, "since_us": 1}},
            "self": {"light": {"on": true, "colour": "warm", "level": 3, "whose": "person", "drawn": true}, "hand": {"pushed": false, "since_us": 1},
                "posture": {"stand": "standing", "share": 98, "since_us": 1}, "health": "ok", "mood": {"energy": 0.3, "warmth": 0.6},
                "timers": {"items": [{"id": 7}, {"id": 8}], "more": 0}, "tasks": [{"id": 1, "status": "running", "line_us": 1}],
                "doing": [], "last": []},
            "signals": {"desk": {"state": "at_desk", "since_us": 1, "sitting_since_us": 1,
                "seen_more": {"drank_times": 1, "ate_times": 0, "work": {"what": "typing", "last_us": 1, "for_s": 3}}}, "camera": true,
                "head": {"hand": false}},
            "happened": {"n": 3, "entries": []},
        })
    }

    fn with(changes: &[(&str, Value)]) -> Value {
        let mut now = world();
        for (at, value) in changes {
            let (above, last) = at.rsplit_once('/').unwrap();
            now.pointer_mut(above).unwrap()[last] = value.clone();
        }
        now
    }

    /// A quiet hour: clocks go on, numbers drift, a head turns, the lamp moves and glows by itself. Nothing has changed.
    #[test]
    fn what_goes_on_by_itself_is_no_change() {
        let later = with(&[
            ("/at_ms", json!(9_000)),
            ("/seq", json!(80)),
            ("/watching_s", json!(3_605)),
            ("/news", json!("someone arrived 1 h ago")),
            ("/people_in_view", json!(0)),
            ("/facing_lamp", json!(1)),
            ("/people/0/ids", json!(["f1", "f2"])),
            ("/people/0/track", json!("f2")),
            ("/people/0/facing", json!(true)),
            ("/people/0/turned", json!("to_lamp")),
            ("/people/0/here_s", json!(3_605)),
            ("/people/0/visit/spoken", json!(true)),
            ("/air/co2_ppm", json!(640)),
            ("/air/pm2_5_ug_m3", json!(4.1)),
            ("/heard/spoke_ms_ago", json!(70_000)),
            ("/seen/face_ms_ago", json!(800)),
            ("/self/hand/since_us", json!(77)),
            ("/self/posture/share", json!(65)),
            ("/self/posture/stand", json!("rising")),
            ("/self/mood/energy", json!(0.8)),
            (
                "/self/doing",
                json!([{"who": "body", "what": "move.nod", "since_us": 5}]),
            ),
            (
                "/self/last",
                json!([{"ask": "s-1-0", "act": "move.nod", "outcome": "did"}]),
            ),
            ("/signals/desk/seen_more/work/last_us", json!(9)),
            ("/signals/desk/seen_more/work/for_s", json!(90)),
            ("/signals/camera", json!(false)),
        ]);
        assert_eq!(differs(&world(), &later), [""; 0]);
        // The same ones, listed otherwise.
        let turned = with(&[("/self/timers/items", json!([{"id": 8}, {"id": 7}]))]);
        assert_eq!(differs(&world(), &turned), [""; 0]);
        // A glow of its own, and a light that was its own idea, one after the other.
        let glows = with(&[(
            "/self/light",
            json!({"on": true, "colour": "pink", "level": 2, "whose": "mood"}),
        )]);
        let mine = with(&[(
            "/self/light",
            json!({"on": true, "colour": "blue", "level": 4, "whose": "lamp"}),
        )]);
        let none = with(&[("/self/light", Value::Null)]);
        assert_eq!(differs(&glows, &mine), [""; 0]);
        assert_eq!(differs(&none, &glows), [""; 0]);
        assert_eq!(differs(&mine, &none), [""; 0]);
        // What a skill paints, one colour after the other.
        let paints = |colour: &str, level: u8| {
            with(&[(
                "/self/light",
                json!({"on": true, "colour": colour, "level": level, "whose": "skill", "skill": "focus"}),
            )])
        };
        assert_eq!(differs(&paints("red", 1), &paints("green", 4)), [""; 0]);
        // Somebody alone, whom a look has shown for long enough or not.
        assert_eq!(
            differs(&world(), &with(&[("/here/people", json!(1))])),
            [""; 0]
        );
        // A face lost for a look, found again as somebody not known yet, further off.
        let lost = with(&[("/people", json!([]))]);
        let found = with(&[(
            "/people",
            json!([{"track": "f9", "visit": {"id": "visit-9-f9"}, "known": false, "near": false}]),
        )]);
        assert_eq!(differs(&world(), &lost), [""; 0]);
        assert_eq!(differs(&lost, &found), [""; 0]);
    }

    /// Each fact a thought is told of, by its name and alone.
    #[test]
    fn each_fact_that_counts_is_a_change_of_its_own() {
        for (at, value, name) in [
            ("/here/someone", json!(false), "somebody is here"),
            ("/here/people", json!(2), "how many are here"),
            ("/people/0/photo", json!("asked"), "a photo to ask about"),
            ("/conversation_open", json!(true), "a talk"),
            (
                "/signals/waits_for",
                json!({"what": "their guess", "since_us": 1}),
                "what the talk waits for",
            ),
            ("/signals/in_need_us", json!(5), "somebody in need"),
            (
                "/signals/desk/state",
                json!("head_down"),
                "how they are at the desk",
            ),
            (
                "/signals/desk/sitting_since_us",
                json!(2),
                "since when they sit",
            ),
            (
                "/signals/desk/seen_more/drank_times",
                json!(2),
                "what they do",
            ),
            (
                "/signals/desk/seen_more/yawned_us",
                json!(5),
                "what they do",
            ),
            (
                "/signals/desk/seen_more/work/what",
                json!("reading"),
                "what they do",
            ),
            ("/heard/music_playing_s", json!(4), "music"),
            ("/room", json!("busy"), "the room"),
            ("/air/feel", json!("stuffy"), "the air"),
            ("/seen/light/dark", json!(true), "dark or light"),
            ("/self/light/level", json!(2), "the light"),
            (
                "/self/light",
                json!({"on": true, "colour": "warm", "level": 3, "whose": "lamp", "asked_by": "l-1"}),
                "the light",
            ),
            ("/self/hand/pushed", json!(true), "a hand"),
            ("/signals/head/hand", json!(true), "a hand"),
            (
                "/self/posture/by_hand",
                json!(true),
                "where somebody had it stand",
            ),
            (
                "/self/unwell",
                json!([{"part": "body", "level": "warn", "says": "x", "since_us": 1}]),
                "what isn't well",
            ),
            ("/self/timers/items", json!([{"id": 7}]), "timers"),
            ("/self/timers/items/0/due_unix_ms", json!(60_000), "timers"),
            ("/self/light/pattern", json!("breathe"), "the light"),
            ("/self/light", Value::Null, "the light"),
            (
                "/self/light",
                json!({"on": true, "colour": "warm", "level": 3, "whose": "skill", "skill": "focus"}),
                "the light",
            ),
            ("/signals/due", json!({"id": 7}), "timers"),
            ("/self/tasks/0/status", json!("done"), "work"),
            ("/muted", json!(true), "what may not be"),
            ("/quiet_hours", json!(true), "what may not be"),
            (
                "/hold",
                json!([{"scope": "all", "why": "x"}]),
                "what may not be",
            ),
            ("/self/signed_out_since_us", json!(5), "signing in"),
            ("/self/meeting", json!({"petted_ms": 5}), "its first day"),
            ("/self/ready", json!(true), "its first day"),
            (
                "/signals/arm_seat",
                json!({"since_us": 5}),
                "why its arm is down",
            ),
            ("/zone", json!("Asia/Tokyo"), "where it is"),
        ] {
            let now = with(&[(at, value)]);
            assert_eq!(differs(&world(), &now), [name], "{at}");
            assert_eq!(differs(&now, &world()), [name], "{at}, and back");
            assert!(differs(&now, &now).is_empty());
        }
    }

    /// Against the last thought's picture small steps add up, and what came and went again in between is none.
    #[test]
    fn it_is_held_against_the_picture_the_last_thought_had() {
        let dim = |level: u8| with(&[("/self/light/level", json!(level))]);
        assert_eq!(differs(&dim(3), &dim(1)), ["the light"]);
        assert!(differs(&dim(3), &dim(3)).is_empty());
        // The world says nothing yet, or nothing any more.
        assert!(differs(&Value::Null, &Value::Null).is_empty());
        assert!(differs(&Value::Null, &world()).contains(&"somebody is here"));
    }

    /// Every field of the view is in one of the two lists. A new one is in neither, until somebody has said which.
    #[test]
    fn each_field_of_the_world_is_a_change_or_is_left_out() {
        let sources = [
            include_str!("brain_world.rs"),
            include_str!("brain_signals.rs"),
            include_str!("world.rs"),
        ];
        let fields = |name: &str| -> Vec<String> {
            let begins = format!("pub struct {name} {{");
            let of = sources
                .iter()
                .find_map(|text| text.split_once(&begins))
                .unwrap_or_else(|| panic!("{name}"));
            (of.1.split("\n}").next().unwrap().lines())
                .filter_map(|line| line.trim().strip_prefix("pub ")?.split_once(':'))
                .map(|(field, _)| field.trim_start_matches("r#").to_owned())
                .collect()
        };
        let here = include_str!("world_differs.rs")
            .split("/// What of each in a list counts")
            .next()
            .unwrap();
        let left: Vec<&str> = LEFT_OUT
            .iter()
            .flat_map(|(names, _)| names.split_whitespace())
            .collect();
        let mut neither = Vec::new();
        for of in [
            "WorldState",
            "WorldView",
            "WorldPerson",
            "WorldHere",
            "WorldHeard",
            "WorldSeen",
            "WorldSelf",
            "WorldSignals",
        ] {
            for field in fields(of) {
                // Those that hold others: what is in them is looked at by itself.
                let holds = ["state", "lamp", "signals"].contains(&field.as_str());
                let counts = here.contains(&format!("[\"{field}\"]"));
                if !holds && !counts && !left.contains(&field.as_str()) {
                    neither.push(format!("{of}.{field}"));
                }
            }
        }
        assert_eq!(neither, [""; 0], "is it a change, or left out, and why?");
    }
}
