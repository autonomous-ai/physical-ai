//! The names the lamp's own parts show light under (`app`, `agent:7` and their like) are refused to a
//! computer's program, and a released program may call itself any of them. Such a source goes on
//! under the bridge's own prefix, and is told back to every client without it, so that the program
//! holds, gives back and hears of its light under the name it chose.
use pai_msgs::LightRequest;
use serde_json::Value;

/// How a source the bridge passes on under another name begins.
const UNDER: &str = "kit:";
/// The topics on which a source is told back.
const TOLD: [&str; 6] = [
    "light/request",
    "light/show",
    "light/reached",
    "light/outranked",
    "act/progress",
    "world/state",
];
/// The lamp's own names of its lights, each with the one programs know.
const KNOWN: [(&str, &str); 3] = [
    (LightRequest::THEIRS, LightRequest::OWN),
    (LightRequest::MOMENT, LightRequest::OWN),
    (LightRequest::SAID, "pai-act"),
];

/// The name `source` is asked under: its own, unless it is one of the lamp's or looks like one the
/// bridge passed on.
pub(crate) fn under(source: &str) -> String {
    let taken = matches!(source, "app" | "pai-act" | "pai-light" | "expression")
        || LightRequest::NAMES.contains(&source)
        || ["agent:", "expression-", UNDER]
            .iter()
            .any(|begins| source.starts_with(begins));
    match taken {
        true => format!("{UNDER}{source}"),
        false => source.to_owned(),
    }
}

/// Whether what `topic` says names sources ([`told`]).
pub(crate) fn tells(topic: &str) -> bool {
    TOLD.contains(&topic)
}

/// A message of such a topic with every source under its program's own name, and each of the lamp's under the one
/// programs know.
pub(crate) fn told(payload: &mut Vec<u8>) {
    let Ok(mut message) = serde_json::from_slice::<Value>(payload) else {
        return;
    };
    if back(&mut message) {
        *payload = message.to_string().into_bytes();
    }
}

fn back(value: &mut Value) -> bool {
    let mut changed = false;
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let named = matches!(key.as_str(), "source" | "by");
                let known = |name: &str| KNOWN.iter().find(|(own, _)| *own == name);
                let name = (value.as_str()).and_then(|name| {
                    name.strip_prefix(UNDER)
                        .or_else(|| known(name).map(|(_, known)| *known))
                });
                match name {
                    Some(name) if named => {
                        *value = Value::from(name);
                        changed = true;
                    }
                    _ => changed |= back(value),
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                changed |= back(value);
            }
        }
        _ => {}
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_of_the_lamps_goes_on_under_the_bridges_and_is_told_back_as_it_was() {
        assert_eq!(under("skill:mine"), "skill:mine");
        assert_eq!(under("mine"), "mine");
        for own in [
            "app",
            "agent:7",
            "expression",
            "expression-glow",
            "pai-act",
            "kit:x",
            "light",
            "light-theirs",
            "light-theirs-moment",
            "pai-act-said",
        ] {
            let passed = under(own);
            assert_eq!(passed, format!("kit:{own}"));
            let said = json!({"request": {"claim": {"source": passed}}, "by": passed});
            let mut payload = said.to_string().into_bytes();
            told(&mut payload);
            let said: Value = serde_json::from_slice(&payload).unwrap();
            assert_eq!(
                said,
                json!({"request": {"claim": {"source": own}}, "by": own})
            );
        }
    }

    #[test]
    fn a_program_is_told_the_lamps_light_under_the_name_it_knows() {
        let light = json!({"on": true, "colour": "blue", "level": 2});
        for (own, known) in [
            ("light-theirs", "light"),
            ("light-theirs-moment", "light"),
            ("pai-act-said", "pai-act"),
        ] {
            let of = |name: &str| {
                let request = json!({"claim": {"source": name}, "light": light});
                [
                    ("light/reached", json!({"source": name, "light": light})),
                    ("light/outranked", json!({"source": name, "by": name})),
                    ("light/request", request.clone()),
                    ("light/show", json!({"request": request})),
                    ("act/progress", json!({"id": "a1", "by": name})),
                    ("world/state", json!({"self": {"last": [{"by": name}]}})),
                ]
            };
            for ((topic, said), (_, told_as)) in of(own).into_iter().zip(of(known)) {
                assert!(tells(topic), "{topic}");
                let mut payload = said.to_string().into_bytes();
                told(&mut payload);
                let got: Value = serde_json::from_slice(&payload).unwrap();
                assert_eq!(got, told_as, "{topic}");
            }
        }
    }
}
