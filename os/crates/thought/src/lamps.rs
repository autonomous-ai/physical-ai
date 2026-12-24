//! Other lamps in the stream (`docs/lamps.md`): what is new of them in `world/state`'s `happened`, and
//! what a step asks of them. The words they are told in are `pai_mind::lamps`', as the talker's.
use crate::record::{Action, Refused};
use pai_mind::lamps::{ANSWERS, INVITE, JOIN, TELL_OP, action};
use pai_msgs::Happened;
use serde_json::Value;

/// Why a step's act for the lamps is left out: it isn't written as the opening shows.
pub const NOT_FOR_LAMPS: &str = "an act for other lamps not as the opening shows it";

/// What came of other lamps since the last look.
#[derive(Debug, Default)]
pub struct News {
    /// The last number taken; none before the first look, which takes nothing said before it.
    n: Option<u64>,
}

impl News {
    pub fn take(&mut self, world: &Value) -> Vec<Happened> {
        let Some(n) = world["happened"]["n"].as_u64() else {
            return Vec::new();
        };
        let Some(had) = self.n.replace(n).filter(|had| *had < n) else {
            return Vec::new();
        };
        let list = pai_mind::lamps::happened(world);
        let entries = list.into_iter().flat_map(|list| list.entries);
        entries
            .filter(|entry| entry.n > had && pai_mind::lamps::told(entry).is_some())
            .collect()
    }
}

/// Whether `entry` is for this lamp to think of at once: words to it, or an invitation or a plan of its.
pub fn for_this_lamp(entry: &Happened) -> bool {
    entry.lamp.as_ref().is_some_and(|said| said.mine)
        || entry.invited.as_ref().is_some_and(|asked| asked.mine)
        || entry.plan.is_some()
}

/// Whether an invitation waits for this lamp's answer.
pub fn waits(world: &Value, now_us: u64) -> bool {
    pai_mind::lamps::happened(world)
        .is_some_and(|list| !pai_mind::lamps::waiting(&list, now_us).is_empty())
}

/// What stands between this lamp and others now, for the moment.
pub fn now(world: &Value, now_us: u64) -> String {
    let list = pai_mind::lamps::happened(world).unwrap_or_default();
    let lines = pai_mind::lamps::now(&list, now_us);
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// Reads `tell lamp-1a2b: words`, `tell all: words`, `invite all: happy wiggle` (`, warm` for a light with
/// it), `join ab12`, `decline ab12: why` or `stop ab12: why`.
pub fn read(text: &str) -> Result<Action, Refused> {
    let refused = || Refused(NOT_FOR_LAMPS);
    let (op, rest) = text
        .trim()
        .split_once(char::is_whitespace)
        .ok_or_else(refused)?;
    let op = op.to_ascii_lowercase();
    let rest = rest.trim();
    let asked = if ANSWERS.contains(&op.as_str()) {
        // `decline ab12: my clock isn't set`: why, for the lamp that asked. A yes carries none.
        let (code, why) = rest.split_once(':').unwrap_or((rest, ""));
        let code = code.trim().trim_end_matches('.');
        if code.contains(char::is_whitespace) {
            return Err(refused());
        }
        let mut answer = action(&op, code, None, None);
        let why = pai_msgs::lamps_line(why, pai_msgs::LAMPS_WHY_MOST);
        if op != JOIN && !why.is_empty() {
            answer.args.insert("why".to_owned(), Value::from(why));
        }
        answer
    } else {
        let (to, what) = rest.split_once(':').ok_or_else(refused)?;
        let to = Some(to.trim()).filter(|to| !to.eq_ignore_ascii_case("all"));
        if to.is_some_and(|to| to.contains(char::is_whitespace)) {
            return Err(refused());
        }
        let what = what.trim();
        match op.as_str() {
            TELL_OP => action(TELL_OP, what.trim_matches('"'), to, None),
            INVITE => {
                let (name, light) = match what.split_once(',') {
                    Some((name, light)) => (name, Some(light.trim().trim_end_matches('.'))),
                    None => (what, None),
                };
                if light.is_some_and(|light| !pai_mind::lamps::together_lights().contains(&light)) {
                    return Err(refused());
                }
                let name = name.trim().trim_end_matches('.').to_ascii_lowercase();
                let name = name.replace([' ', '-'], "_");
                if light.is_none() && pai_mind::lamps::together_lights().contains(&name.as_str()) {
                    // A light alone.
                    action(INVITE, pai_msgs::LampsAsk::LIGHT_ALONE, to, Some(&name))
                } else if pai_msgs::BodyMoveRequest::NAMED.contains(&name.as_str()) {
                    action(INVITE, &name, to, light)
                } else {
                    return Err(refused());
                }
            }
            _ => return Err(refused()),
        }
    };
    asked.check().map_err(|_| refused())?;
    Ok(asked)
}

/// The act in words, for what the step is told came of it.
pub fn asked(action: &Action) -> String {
    let of = |name: &str| action.args.get(name).and_then(Value::as_str);
    let op = of("do").unwrap_or(TELL_OP);
    if ANSWERS.contains(&op) {
        return format!("lamps {op} {}", action.what);
    }
    format!("lamps {op} {}: {}", of("to").unwrap_or("all"), action.what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_stream_writes_plain_words_and_they_become_one_act() {
        for (text, what, args) in [
            (
                "tell lamp-1a2b: Lunch: now {really}!",
                "Lunch: now {really}!",
                json!({"do": "tell", "to": "lamp-1a2b"}),
            ),
            (
                "tell all: \"Good morning\"",
                "Good morning",
                json!({"do": "tell"}),
            ),
            (
                "invite all: happy wiggle",
                "happy_wiggle",
                json!({"do": "invite"}),
            ),
            (
                "Invite lamp-1a2b: nod, warm",
                "nod",
                json!({"do": "invite", "to": "lamp-1a2b", "light": {"what": "warm"}}),
            ),
            (
                "invite all: warm",
                "light",
                json!({"do": "invite", "light": {"what": "warm"}}),
            ),
            (
                "invite lamp-1a2b: White.",
                "light",
                json!({"do": "invite", "to": "lamp-1a2b", "light": {"what": "white"}}),
            ),
            (
                "invite all: nod, blue",
                "nod",
                json!({"do": "invite", "light": {"what": "blue"}}),
            ),
            ("join ab12.", "ab12", json!({"do": "join"})),
            ("decline ab12", "ab12", json!({"do": "decline"})),
            (
                "decline ab12: sorry, my clock isn't set",
                "ab12",
                json!({"do": "decline", "why": "sorry, my clock isn't set"}),
            ),
            ("join ab12: yes!", "ab12", json!({"do": "join"})),
        ] {
            let read = read(text).unwrap();
            assert_eq!(
                (read.what.as_str(), json!(read.args)),
                (what, args),
                "{text}"
            );
        }
        for text in [
            "",
            "tell",
            "tell all",
            "tell all:",
            "tell the other lamp: hi",
            "invite all: explode",
            "invite all: nod, strobe",
            "invite all: settle",
            "join",
            "join me now",
            "run all: x",
        ] {
            assert_eq!(read(text), Err(Refused(NOT_FOR_LAMPS)), "{text}");
        }
        assert_eq!(asked(&read("tell all: hi").unwrap()), "lamps tell all: hi");
        assert_eq!(asked(&read("join ab12").unwrap()), "lamps join ab12");
    }

    #[test]
    fn each_entry_is_taken_once_and_none_from_before_the_start() {
        let said = |n: u64| {
            json!({"n": n, "kind": "lamp_said", "at_us": n, "since_us": n, "ref": "m",
            "lamp": {"id": "m", "from": "lamp-1a2b", "mine": true, "text": "hi", "in_a_row": 1, "at_us": n}})
        };
        let world = |to: u64| {
            let entries: Vec<Value> = (1..=to).map(said).collect();
            json!({"happened": {"n": to, "entries": entries}})
        };
        let mut news = News::default();
        assert!(news.take(&world(2)).is_empty());
        assert!(news.take(&json!({})).is_empty());
        let new = news.take(&world(4));
        assert_eq!(new.iter().map(|entry| entry.n).collect::<Vec<_>>(), [3, 4]);
        assert!(new.iter().all(for_this_lamp));
        assert!(news.take(&world(4)).is_empty());
    }

    /// An invitation starts a step at once, is told with how soon it begins, and the step's `join`
    /// goes to `pai-act` as one act of the lamp's own.
    #[tokio::test]
    async fn an_invitation_starts_a_step_and_its_answer_is_asked_of_pai_act() {
        use crate::stream::{Fresh, Out, Stream, View, act_requests};
        use pai_mind::model::{Scripted, Turn};
        let entry: Happened = serde_json::from_value(json!({"n": 4, "kind": "lamp_invited",
            "at_us": 1_000_000, "since_us": 1_000_000, "ref": "ab12",
            "invited": {"code": "ab12", "from": "lamp-1a2b", "mine": true, "can": true,
                "actions": [{"kind": "body", "what": "nod"}], "start_us": 12_000_000, "at_us": 1_000_000}}))
        .unwrap();
        let view = View {
            awake: true,
            world: json!({"happened": {"n": 4, "entries": [entry.clone()]}}),
            ..View::default()
        };
        let said = "thought: fun\nactions:\n- lamps: join ab12";
        let model = Scripted::new(vec![Turn::says(&[said])]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let fresh = Fresh {
            lamps: vec![entry],
            cause_id: Some("ab12".into()),
            ..Fresh::default()
        };
        let mut out = stream.poll(2_000_000, &view, fresh);
        for _ in 0..200 {
            if !out.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            out = stream.poll(2_000_000, &view, Fresh::default());
        }
        let told = model.asked()[0].words.clone();
        assert!(
            told.contains("asked you to do this together: nod; its code is ab12"),
            "{told}"
        );
        assert!(
            told.contains("nod together, code ab12, begins in 10 s."),
            "{told}"
        );
        let Some(Out::Step(step, _)) = out.first() else {
            panic!("{out:?}")
        };
        assert_eq!(step.cause_id.as_deref(), Some("ab12"));
        let acts = act_requests(step, 3_000_000);
        assert_eq!(acts.len(), 1);
        assert_eq!(
            (acts[0].action.what.as_str(), &acts[0].action.args["do"]),
            ("ab12", &json!("join"))
        );
        assert!(acts[0].asked_by.is_none() && acts[0].check().is_ok());
    }
}
